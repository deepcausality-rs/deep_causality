/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_haft::Functor;
use deep_causality_multivector::{CausalMultiVector, Metric};
use deep_causality_num_complex::Complex;
use deep_causality_physics::{
    ChemicalPotentialGradient, Concentration, Mobility, OrderParameter, PhysicsErrorEnum,
    VectorPotential, cahn_hilliard_flux_kernel, ginzburg_landau_free_energy_kernel,
};
use deep_causality_tensor::CausalTensor;

#[test]
fn test_ginzburg_landau_zero() {
    let psi = OrderParameter::new(Complex::new(0.0, 0.0));
    let alpha = -1.0;
    let beta = 1.0;
    let grad = CausalMultiVector::new(vec![0.0; 4], Metric::Euclidean(2)).unwrap();
    let grad_complex =
        deep_causality_multivector::CausalMultiVectorWitness::fmap(grad, |x| Complex::new(x, 0.0));

    let res = ginzburg_landau_free_energy_kernel::<f64>(psi, alpha, beta, &grad_complex, None);
    assert!(res.is_ok());
    assert_eq!(res.unwrap().value(), 0.0);
}

#[test]
fn test_ginzburg_landau_uniform() {
    let psi = OrderParameter::new(Complex::new(1.0, 0.0));
    let alpha = 1.0;
    let beta = 2.0;
    let grad = CausalMultiVector::new(vec![0.0; 4], Metric::Euclidean(2)).unwrap();
    let grad_complex =
        deep_causality_multivector::CausalMultiVectorWitness::fmap(grad, |x| Complex::new(x, 0.0));

    // F = 1*1 + (2/2)*1 + 0 = 2
    let res = ginzburg_landau_free_energy_kernel::<f64>(psi, alpha, beta, &grad_complex, None);
    assert!(res.is_ok());
    assert!((res.unwrap().value() - 2.0).abs() < 1e-10);
}

#[test]
fn test_ginzburg_landau_with_vector_potential() {
    let psi = OrderParameter::new(Complex::new(1.0, 0.0));
    let alpha = 1.0;
    let beta = 1.0;

    // Gradient of psi (complex)
    let grad = CausalMultiVector::new(vec![0.0; 4], Metric::Euclidean(2)).unwrap();
    let grad_complex =
        deep_causality_multivector::CausalMultiVectorWitness::fmap(grad, |x| Complex::new(x, 0.0));

    // Vector potential A (real)
    let a_field = CausalMultiVector::new(vec![0.0, 0.1, 0.2, 0.0], Metric::Euclidean(2)).unwrap();
    let vector_potential = VectorPotential::new(a_field);

    let res = ginzburg_landau_free_energy_kernel::<f64>(
        psi,
        alpha,
        beta,
        &grad_complex,
        Some(&vector_potential),
    );
    // A uniform psi = 1 costs |A|^2 = 0.01 + 0.04 = 0.05 on top of 1 + 1/2.
    assert!((res.unwrap().value() - 1.55).abs() < 1e-12);
}

#[test]
fn test_ginzburg_landau_is_gauge_invariant() {
    // psi -> psi e^(i chi), A -> A + grad chi, grad psi -> (grad psi + i psi grad chi) e^(i chi)
    // leaves the free energy unchanged. The opposite sign of A in the kernel fails this.
    let psi = Complex::new(0.8, -0.3);
    let grad = [Complex::new(0.5, 0.2), Complex::new(-0.7, 1.1)];
    let a = [0.4, -0.9];
    let (chi, dchi) = (0.6_f64, [1.3, -0.25]);
    let phase = Complex::new(chi.cos(), chi.sin());
    let i = Complex::new(0.0, 1.0);
    let zero = Complex::new(0.0, 0.0);

    let energy = |psi: Complex<f64>, g: [Complex<f64>; 2], a: [f64; 2]| {
        let g = CausalMultiVector::new(vec![zero, g[0], g[1], zero], Metric::Euclidean(2));
        let a = CausalMultiVector::new(vec![0.0, a[0], a[1], 0.0], Metric::Euclidean(2));
        ginzburg_landau_free_energy_kernel(
            OrderParameter::new(psi),
            -1.0,
            2.0,
            &g.unwrap(),
            Some(&VectorPotential::new(a.unwrap())),
        )
        .unwrap()
        .value()
    };

    let rotated: Vec<Complex<f64>> = (0..2)
        .map(|k| (grad[k] + i * psi * Complex::new(dchi[k], 0.0)) * phase)
        .collect();
    let before = energy(psi, grad, a);
    let after = energy(
        psi * phase,
        [rotated[0], rotated[1]],
        [a[0] + dchi[0], a[1] + dchi[1]],
    );
    assert!((before - after).abs() < 1e-14, "{before} against {after}");
}

#[test]
fn test_ginzburg_landau_gradient_term_is_the_sum_of_squared_moduli() {
    // psi = 0 leaves |3 + 4i|^2 + |1 - 2i|^2 = 30.
    let c = Complex::<f64>::new;
    let g = CausalMultiVector::new(
        vec![c(0.0, 0.0), c(3.0, 4.0), c(1.0, -2.0), c(0.0, 0.0)],
        Metric::Euclidean(2),
    );
    let f = ginzburg_landau_free_energy_kernel(
        OrderParameter::new(c(0.0, 0.0)),
        1.0,
        1.0,
        &g.unwrap(),
        None,
    );
    assert_eq!(f.unwrap().value(), 30.0);
}

#[test]
fn test_phase_kernels_refuse_a_non_finite_result() {
    let zero = Complex::<f64>::new(0.0, 0.0);
    let flat = CausalMultiVector::new(vec![zero; 4], Metric::Euclidean(2)).unwrap();
    let one = OrderParameter::new(Complex::new(1.0, 0.0));
    for alpha in [f64::NAN, f64::INFINITY] {
        assert!(matches!(
            ginzburg_landau_free_energy_kernel(one, alpha, 1.0, &flat, None)
                .unwrap_err()
                .0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ));
    }

    let c = Concentration::new(CausalTensor::new(vec![0.5], vec![1]).unwrap()).unwrap();
    let grad = ChemicalPotentialGradient::new(CausalTensor::new(vec![f64::NAN], vec![1]).unwrap());
    assert!(matches!(
        cahn_hilliard_flux_kernel(&c, Mobility::new(1.0).unwrap(), &grad)
            .unwrap_err()
            .0,
        PhysicsErrorEnum::NumericalInstability { .. }
    ));
}

#[test]
fn test_cahn_hilliard_flux_vanishes_outside_the_physical_range() {
    // At c = 1.5 the bare mobility c (1 - c) is -0.75, which would drive the flux uphill.
    let c = Concentration::new(CausalTensor::new(vec![1.5], vec![1]).unwrap()).unwrap();
    let grad = ChemicalPotentialGradient::new(CausalTensor::new(vec![10.0], vec![1]).unwrap());
    let flux = cahn_hilliard_flux_kernel::<f64>(&c, Mobility::new(2.0).unwrap(), &grad).unwrap();
    assert_eq!(flux.data()[0], 0.0);
}

#[test]
fn test_ginzburg_landau_superconducting_state() {
    // Alpha < 0 corresponds to superconducting state
    let psi = OrderParameter::new(Complex::new(1.0, 0.5));
    let alpha = -1.0; // Below Tc
    let beta = 1.0;
    let grad = CausalMultiVector::new(vec![0.0; 4], Metric::Euclidean(2)).unwrap();
    let grad_complex =
        deep_causality_multivector::CausalMultiVectorWitness::fmap(grad, |x| Complex::new(x, 0.0));

    let res = ginzburg_landau_free_energy_kernel::<f64>(psi, alpha, beta, &grad_complex, None);
    assert!(res.is_ok());

    // |psi|^2 = 1 + 0.25 = 1.25, |psi|^4 = 1.5625
    // F = -1 * 1.25 + (1/2) * 1.5625 = -1.25 + 0.78125 = -0.46875
    let energy = res.unwrap();
    assert!(
        (energy.value() - (-0.46875)).abs() < 1e-12,
        "F = {}, expected -0.46875",
        energy.value()
    );
    assert!(energy.value() < 0.0); // Negative energy in superconducting state
}

#[test]
fn test_ginzburg_landau_complex_order_parameter() {
    let psi = OrderParameter::new(Complex::new(0.5, 0.5));
    let alpha = 0.0;
    let beta = 4.0;
    let grad = CausalMultiVector::new(vec![0.0; 4], Metric::Euclidean(2)).unwrap();
    let grad_complex =
        deep_causality_multivector::CausalMultiVectorWitness::fmap(grad, |x| Complex::new(x, 0.0));

    let res = ginzburg_landau_free_energy_kernel::<f64>(psi, alpha, beta, &grad_complex, None);
    assert!(res.is_ok());

    // |psi|^2 = 0.5, |psi|^4 = 0.25
    // F = 0 + (4/2) * 0.25 = 0.5
    let energy = res.unwrap();
    assert!((energy.value() - 0.5).abs() < 1e-10);
}

#[test]
fn test_ginzburg_landau_error_metric_mismatch() {
    let psi = OrderParameter::new(Complex::new(1.0, 0.0));

    // Gradient in Euclidean(2) metric
    let grad = CausalMultiVector::new(vec![0.0; 4], Metric::Euclidean(2)).unwrap();
    let grad_complex =
        deep_causality_multivector::CausalMultiVectorWitness::fmap(grad, |x| Complex::new(x, 0.0));

    // Vector potential in different metric (Euclidean(3))
    let a_field = CausalMultiVector::new(vec![0.0; 8], Metric::Euclidean(3)).unwrap();
    let vector_potential = VectorPotential::new(a_field);

    let res = ginzburg_landau_free_energy_kernel::<f64>(
        psi,
        1.0,
        1.0,
        &grad_complex,
        Some(&vector_potential),
    );
    assert!(
        matches!(
            res.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_ginzburg_landau_accepts_a_vector_potential_of_matching_size() {
    // `Metric::Euclidean(n)` fixes the component count, so a vector potential built from the same
    // metric as the gradient always matches and the kernel's length guard cannot fire from here.
    // The value is asserted rather than the status alone.
    //
    // psi = 1, alpha = beta = 1, zero gradient and zero potential:
    //   F = alpha |psi|^2 + (beta/2) |psi|^4 = 1 + 0.5 = 1.5
    let psi = OrderParameter::new(Complex::new(1.0, 0.0));

    let grad = CausalMultiVector::new(vec![0.0; 4], Metric::Euclidean(2)).unwrap();
    let grad_complex =
        deep_causality_multivector::CausalMultiVectorWitness::fmap(grad, |x| Complex::new(x, 0.0));

    let a_field = CausalMultiVector::new(vec![0.0; 4], Metric::Euclidean(2)).unwrap();
    let vector_potential = VectorPotential::new(a_field);

    let energy = ginzburg_landau_free_energy_kernel::<f64>(
        psi,
        1.0,
        1.0,
        &grad_complex,
        Some(&vector_potential),
    )
    .unwrap();
    assert!(
        (energy.value() - 1.5).abs() < 1e-12,
        "F = {}, expected 1.5",
        energy.value()
    );
}

#[test]
fn test_cahn_hilliard_flux() {
    let conc = Concentration::new(CausalTensor::new(vec![0.5], vec![1]).unwrap()).unwrap();
    let m = Mobility::new(2.0).unwrap();
    let grad = ChemicalPotentialGradient::new(CausalTensor::new(vec![10.0], vec![1]).unwrap());

    let res = cahn_hilliard_flux_kernel::<f64>(&conc, m, &grad);
    assert!(res.is_ok());

    let flux = res.unwrap();
    // M(c) = 2.0 * 0.5 * (1 - 0.5) = 2.0 * 0.25 = 0.5
    // J = -0.5 * 10.0 = -5.0
    assert!((flux.data()[0] - (-5.0)).abs() < 1e-10);
}

#[test]
fn test_cahn_hilliard_flux_pure_phase_c0() {
    // c = 0 → M(c) = 0 → no flux
    let conc = Concentration::new(CausalTensor::new(vec![0.0], vec![1]).unwrap()).unwrap();
    let m = Mobility::new(2.0).unwrap();
    let grad = ChemicalPotentialGradient::new(CausalTensor::new(vec![10.0], vec![1]).unwrap());

    let res = cahn_hilliard_flux_kernel::<f64>(&conc, m, &grad);
    assert!(res.is_ok());

    let flux = res.unwrap();
    // M(0) = 0, J = 0
    assert!((flux.data()[0]).abs() < 1e-10);
}

#[test]
fn test_cahn_hilliard_flux_pure_phase_c1() {
    // c = 1 → M(c) = 0 → no flux
    let conc = Concentration::new(CausalTensor::new(vec![1.0], vec![1]).unwrap()).unwrap();
    let m = Mobility::new(2.0).unwrap();
    let grad = ChemicalPotentialGradient::new(CausalTensor::new(vec![10.0], vec![1]).unwrap());

    let res = cahn_hilliard_flux_kernel::<f64>(&conc, m, &grad);
    assert!(res.is_ok());

    let flux = res.unwrap();
    // M(1) = 0, J = 0
    assert!((flux.data()[0]).abs() < 1e-10);
}

#[test]
fn test_cahn_hilliard_flux_error_dimension_mismatch() {
    // Different shapes for concentration and gradient
    let conc = Concentration::new(CausalTensor::new(vec![0.5, 0.5], vec![2]).unwrap()).unwrap();
    let m = Mobility::new(1.0).unwrap();
    let grad = ChemicalPotentialGradient::new(CausalTensor::new(vec![1.0], vec![1]).unwrap());

    let res = cahn_hilliard_flux_kernel::<f64>(&conc, m, &grad);
    assert!(
        matches!(
            res.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_cahn_hilliard_flux_multi_element() {
    // Multi-element field
    let conc =
        Concentration::new(CausalTensor::new(vec![0.5, 0.25, 0.75], vec![3]).unwrap()).unwrap();
    let m = Mobility::new(1.0).unwrap();
    let grad =
        ChemicalPotentialGradient::new(CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap());

    let res = cahn_hilliard_flux_kernel::<f64>(&conc, m, &grad);
    assert!(res.is_ok());

    let flux = res.unwrap();
    // M(0.5) = 0.25, J[0] = -0.25 * 1 = -0.25
    // M(0.25) = 0.25 * 0.75 = 0.1875, J[1] = -0.1875 * 2 = -0.375
    // M(0.75) = 0.75 * 0.25 = 0.1875, J[2] = -0.1875 * 3 = -0.5625
    assert!((flux.data()[0] - (-0.25)).abs() < 1e-10);
    assert!((flux.data()[1] - (-0.375)).abs() < 1e-10);
    assert!((flux.data()[2] - (-0.5625)).abs() < 1e-10);
}

// NOTE on two defensively-unreachable size guards in the condensed-phase
// kernels:
//   * phase.rs:70-72 — "Vector size mismatch" in
//     `ginzburg_landau_free_energy_kernel`. By the time this runs the kernel has
//     already verified `a.metric() == gradient_psi.metric()` (line 58). For
//     `CausalMultiVector` the metric fully determines the component count, so
//     equal metrics imply `a.data().len() == grad_data.len()`; the length guard
//     can never fire. (See `test_ginzburg_landau_error_vector_size_mismatch`.)
//   * phase.rs:154-156 — "Mobility field size does not match gradient field
//     size" in `cahn_hilliard_flux_kernel`. `mobility_field` is derived
//     element-wise from `c_tensor`, whose shape was already required to equal
//     `grad_mu.shape()` (line 132), so `m_data.len() == g_data.len()` always
//     holds and this guard is unreachable.

#[test]
fn test_cahn_hilliard_flux_refuses_non_finite_input_where_the_mobility_vanishes() {
    // At c = 1.5 the degenerate mobility is clamped to zero.
    let flux = |c: f64, m: f64, g: f64| {
        cahn_hilliard_flux_kernel(
            &Concentration::new_unchecked(CausalTensor::new(vec![c], vec![1]).unwrap()),
            Mobility::new_unchecked(m),
            &ChemicalPotentialGradient::new(CausalTensor::new(vec![g], vec![1]).unwrap()),
        )
    };
    assert_eq!(flux(1.5, 1.0, 1.0).unwrap().data()[0], 0.0);
    for bad in [f64::NAN, f64::INFINITY] {
        for result in [
            flux(bad, 1.0, 1.0),
            flux(1.5, bad, 1.0),
            flux(1.5, 1.0, bad),
        ] {
            assert!(matches!(
                result.unwrap_err().0,
                PhysicsErrorEnum::NumericalInstability { .. }
            ));
        }
    }
}
