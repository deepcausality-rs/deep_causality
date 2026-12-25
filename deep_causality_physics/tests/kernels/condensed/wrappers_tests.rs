/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_haft::Functor;
use deep_causality_multivector::{CausalMultiVector, Metric};
use deep_causality_num_complex::Complex;
use deep_causality_physics::{
    ChemicalPotentialGradient, Concentration, Displacement, Energy, Length, Mobility, Momentum,
    OrderParameter, QuantumEigenvector, QuantumMetric, QuantumVelocity, Ratio, Speed, Stiffness,
    TwistAngle, VectorPotential, bistritzer_macdonald, bistritzer_macdonald_kernel,
    cahn_hilliard_flux, effective_band_drude_weight, foppl_von_karman_strain,
    foppl_von_karman_strain_kernel, foppl_von_karman_strain_simple,
    foppl_von_karman_strain_simple_kernel, ginzburg_landau_free_energy,
    ginzburg_landau_free_energy_kernel, quantum_geometric_tensor, quantum_geometric_tensor_kernel,
    quasi_qgt,
};
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{Manifold, PointCloud, SimplicialManifold};

// ============================================================================
// QGT Wrappers
// ============================================================================

#[test]
fn test_wrapper_qgt() {
    let energies = CausalTensor::new(vec![0.0, 1.0], vec![2]).unwrap();
    let u = QuantumEigenvector::new(
        CausalTensor::new(vec![Complex::new(1.0, 0.0); 4], vec![2, 2]).unwrap(),
    );
    let v = QuantumVelocity::new(
        CausalTensor::new(vec![Complex::new(0.0, 0.0); 4], vec![2, 2]).unwrap(),
    );

    // Delegation, not merely success: `assert!(effect.is_ok())` alone passed even when a wrapper
    // discarded its kernel's answer and returned a constant.
    let effect = quantum_geometric_tensor::<f64>(&energies, &u, &v, &v, 0, 1e-12);
    assert_eq!(
        effect.value_cloned().unwrap(),
        quantum_geometric_tensor_kernel::<f64>(&energies, &u, &v, &v, 0, 1e-12).unwrap(),
        "quantum_geometric_tensor must carry the value its kernel produced"
    );
}

#[test]
fn test_wrapper_quasi_qgt() {
    // Eigenvectors e_0, e_1 with v_x = sigma_x and v_y = sigma_y, bands one apart:
    // <0|v_x|1> <1|v_y|0> = 1 * i.
    let z = |re: f64, im: f64| Complex::new(re, im);
    let tensor = |d: [Complex<f64>; 4]| CausalTensor::new(d.to_vec(), vec![2, 2]).unwrap();
    let zero = z(0.0, 0.0);
    let one = z(1.0, 0.0);
    let energies = CausalTensor::new(vec![0.0, 1.0], vec![2]).unwrap();
    let u = QuantumEigenvector::new(tensor([one, zero, zero, one]));
    let v_x = QuantumVelocity::new(tensor([zero, one, one, zero]));
    let v_y = QuantumVelocity::new(tensor([zero, z(0.0, -1.0), z(0.0, 1.0), zero]));

    let effect = quasi_qgt::<f64>(&energies, &u, &v_x, &v_y, 0, 0.0);
    let q = effect.value_cloned().unwrap();
    assert!(q.re.abs() < 1e-15 && (q.im - 1.0).abs() < 1e-15, "{q:?}");
}

#[test]
fn test_wrapper_effective_band_drude_weight() {
    let energy_n = Energy::new(1.0).unwrap();
    let energy_0 = Energy::new(0.0).unwrap();
    let curvature = 0.5;
    let metric = QuantumMetric::new(2.0).unwrap();
    let lattice = Length::new(1.0).unwrap();

    let effect = effective_band_drude_weight::<f64>(energy_n, energy_0, curvature, metric, lattice);
    assert!(effect.is_ok());

    if let Some(bdw) = effect.value() {
        // (0.5 + 1.0*2.0) * 1.0^2 = 2.5
        assert!((bdw.value() - 2.5).abs() < 1e-10);
    }
}

#[test]
fn test_wrapper_effective_band_drude_weight_error() {
    let energy_n = Energy::new(1.0).unwrap();
    let energy_0 = Energy::new(0.0).unwrap();
    let curvature = f64::INFINITY; // Error case
    let metric = QuantumMetric::new(1.0).unwrap();
    let lattice = Length::new(1.0).unwrap();

    let effect = effective_band_drude_weight::<f64>(energy_n, energy_0, curvature, metric, lattice);
    // A wrapper forwards its kernel's refusal through a `CausalityError`, which keeps the
    // `PhysicsError` text. Asserting the text is how the *reason* stays pinned once the
    // variant itself is erased by the effect channel.
    let err = effect.error().expect("the call must fail");
    assert!(
        err.to_string().contains("Numerical Instability"),
        "expected a Numerical Instability refusal, got {err}"
    );
}

// ============================================================================
// Moiré Wrappers
// ============================================================================

#[test]
fn test_wrapper_moire() {
    let theta = TwistAngle::new(0.1).unwrap();
    let w = Energy::new(0.1).unwrap();
    let vf = Speed::new(1e5).unwrap();
    let k = Momentum::default();

    // Delegation, not merely success.
    let effect = bistritzer_macdonald::<f64>(theta, w, vf, k.clone(), 1);
    let carried = effect.value_cloned().unwrap();
    let direct = bistritzer_macdonald_kernel::<f64>(theta, w, vf, k, 1).unwrap();
    assert_eq!(
        carried.as_slice(),
        direct.as_slice(),
        "bistritzer_macdonald must carry the value its kernel produced"
    );
}

#[test]
fn test_wrapper_moire_magic_angle() {
    // Magic angle ~1.1° ≈ 0.019 radians
    // Note: The bistritzer_macdonald kernel may have specific validation
    let theta = TwistAngle::new(0.019).unwrap();
    let w = Energy::new(0.11).unwrap(); // ~110 meV interlayer coupling
    let vf = Speed::new(1e6).unwrap(); // Fermi velocity
    let k = Momentum::default();

    // A cutoff of 2 exceeds what the kernel supports, so the wrapper must forward the refusal.
    // `is_ok() || is_err()` is true for every result and asserted nothing.
    let effect = bistritzer_macdonald::<f64>(theta, w, vf, k, 2);
    // The refusal must name its cause: a wrapper forwards the kernel's `PhysicsError`
    // text through a `CausalityError`, and asserting it keeps the *reason* pinned.
    assert!(
        effect
            .error()
            .expect("the call must fail")
            .to_string()
            .contains("Calculation Error: Only shell_cutoff=1 is currently supported"),
        "unexpected refusal: {:?}",
        effect.error()
    );

    assert!(
        effect.is_err(),
        "an unsupported shell cutoff must be refused by the wrapper"
    );
}

// ============================================================================
// Strain Wrappers
// ============================================================================

#[test]
fn test_wrapper_strain_simple() {
    let eps = Displacement::new(CausalTensor::new(vec![1.0; 4], vec![2, 2]).unwrap());
    let e = Stiffness::<f64>::new(100.0).unwrap();
    let nu = Ratio::new(0.3).unwrap();

    // Delegation, not merely success.
    let effect = foppl_von_karman_strain_simple::<f64>(&eps, e, nu);
    let carried = effect.value_cloned().unwrap();
    let direct = foppl_von_karman_strain_simple_kernel::<f64>(&eps, e, nu).unwrap();
    assert_eq!(
        carried.as_slice(),
        direct.as_slice(),
        "foppl_von_karman_strain_simple must carry the value its kernel produced"
    );
}

fn create_flat_manifold() -> SimplicialManifold<f64, f64> {
    let points = CausalTensor::new(vec![0.0, 0.0, 1.0, 0.0, 0.5, 0.866], vec![3, 2]).unwrap();
    let point_cloud =
        PointCloud::new(points, CausalTensor::new(vec![0.0; 3], vec![3]).unwrap(), 0).unwrap();
    let complex = point_cloud.triangulate(1.1).unwrap();
    let num = complex.total_simplices();
    Manifold::new(
        complex,
        CausalTensor::new(vec![0.0; num], vec![num]).unwrap(),
        0,
    )
    .unwrap()
}

#[test]
fn test_wrapper_strain_full() {
    let man = create_flat_manifold();
    let e = Stiffness::<f64>::new(100.0).unwrap();
    let nu = Ratio::new(0.3).unwrap();

    // Delegation, not merely success.
    let effect = foppl_von_karman_strain::<f64>(&man, &man, e, nu);
    let carried = effect.value_cloned().unwrap();
    let direct = foppl_von_karman_strain_kernel::<f64>(&man, &man, e, nu).unwrap();
    assert_eq!(
        carried.as_slice(),
        direct.as_slice(),
        "foppl_von_karman_strain must carry the value its kernel produced"
    );
}

// ============================================================================
// Phase Wrappers
// ============================================================================

#[test]
fn test_wrapper_phase() {
    let psi = OrderParameter::default();
    let grad = CausalMultiVector::new(vec![0.0; 4], Metric::Euclidean(2)).unwrap();
    let grad_c =
        deep_causality_multivector::CausalMultiVectorWitness::fmap(grad, |x| Complex::new(x, 0.0));

    // Delegation, not merely success.
    let effect = ginzburg_landau_free_energy::<f64>(psi, -1.0, 1.0, &grad_c, None);
    assert_eq!(
        effect.value_cloned().unwrap(),
        ginzburg_landau_free_energy_kernel::<f64>(psi, -1.0, 1.0, &grad_c, None).unwrap(),
        "ginzburg_landau_free_energy must carry the value its kernel produced"
    );
}

#[test]
fn test_wrapper_cahn_hilliard_flux() {
    let conc = Concentration::new(CausalTensor::new(vec![0.5], vec![1]).unwrap()).unwrap();
    let m = Mobility::new(2.0).unwrap();
    let grad = ChemicalPotentialGradient::new(CausalTensor::new(vec![10.0], vec![1]).unwrap());

    let effect = cahn_hilliard_flux::<f64>(&conc, m, &grad);
    assert!(effect.is_ok());

    if let Some(flux) = effect.value() {
        // M(0.5) = 0.5 * 0.5 * 2.0 = 0.5
        // J = -0.5 * 10 = -5.0
        assert!((flux.data()[0] - (-5.0)).abs() < 1e-10);
    }
}

#[test]
fn test_wrapper_cahn_hilliard_flux_error() {
    // Dimension mismatch
    let conc = Concentration::new(CausalTensor::new(vec![0.5, 0.5], vec![2]).unwrap()).unwrap();
    let m = Mobility::new(1.0).unwrap();
    let grad = ChemicalPotentialGradient::new(CausalTensor::new(vec![1.0], vec![1]).unwrap());

    let effect = cahn_hilliard_flux::<f64>(&conc, m, &grad);
    // A wrapper forwards its kernel's refusal through a `CausalityError`, which keeps the
    // `PhysicsError` text. Asserting the text is how the *reason* stays pinned once the
    // variant itself is erased by the effect channel.
    let err = effect.error().expect("the call must fail");
    assert!(
        err.to_string().contains("Dimension Mismatch"),
        "expected a Dimension Mismatch refusal, got {err}"
    );
}

// ============================================================================
// Error Propagation Tests
// ============================================================================

#[test]
fn test_wrapper_qgt_error_propagation() {
    let energies = CausalTensor::new(vec![0.0, 1.0], vec![2]).unwrap();
    // Wrong shape: 1D instead of 2D
    let u = QuantumEigenvector::new(
        CausalTensor::new(vec![Complex::new(1.0, 0.0); 4], vec![4]).unwrap(),
    );
    let v = QuantumVelocity::new(
        CausalTensor::new(vec![Complex::new(0.0, 0.0); 4], vec![2, 2]).unwrap(),
    );

    let effect = quantum_geometric_tensor::<f64>(&energies, &u, &v, &v, 0, 1e-12);
    // A wrapper forwards its kernel's refusal through a `CausalityError`, which keeps the
    // `PhysicsError` text. Asserting the text is how the *reason* stays pinned once the
    // variant itself is erased by the effect channel.
    let err = effect.error().expect("the call must fail");
    assert!(
        err.to_string().contains("Dimension Mismatch"),
        "expected a Dimension Mismatch refusal, got {err}"
    );
}

#[test]
fn test_wrapper_quasi_qgt_error_propagation() {
    // Exercises the Err branch of the quasi_qgt wrapper (wrappers.rs:64).
    let energies = CausalTensor::new(vec![0.0, 1.0], vec![2]).unwrap();
    // Wrong shape eigenvector -> kernel error.
    let u = QuantumEigenvector::new(
        CausalTensor::new(vec![Complex::new(1.0, 0.0); 4], vec![4]).unwrap(),
    );
    let v = QuantumVelocity::new(
        CausalTensor::new(vec![Complex::new(0.0, 0.0); 4], vec![2, 2]).unwrap(),
    );

    let effect = quasi_qgt::<f64>(&energies, &u, &v, &v, 0, 1e-12);
    // A wrapper forwards its kernel's refusal through a `CausalityError`, which keeps the
    // `PhysicsError` text. Asserting the text is how the *reason* stays pinned once the
    // variant itself is erased by the effect channel.
    let err = effect.error().expect("the call must fail");
    assert!(
        err.to_string().contains("Dimension Mismatch"),
        "expected a Dimension Mismatch refusal, got {err}"
    );
}

#[test]
fn test_wrapper_strain_simple_error_propagation() {
    // Rank-1 strain tensor -> DimensionMismatch in kernel, exercising the
    // Err branch of foppl_von_karman_strain_simple wrapper (wrappers.rs:124).
    let eps = Displacement::new(CausalTensor::new(vec![1.0; 4], vec![4]).unwrap());
    let e = Stiffness::<f64>::new(100.0).unwrap();
    let nu = Ratio::new(0.3).unwrap();

    let effect = foppl_von_karman_strain_simple::<f64>(&eps, e, nu);
    // A wrapper forwards its kernel's refusal through a `CausalityError`, which keeps the
    // `PhysicsError` text. Asserting the text is how the *reason* stays pinned once the
    // variant itself is erased by the effect channel.
    let err = effect.error().expect("the call must fail");
    assert!(
        err.to_string().contains("Dimension Mismatch"),
        "expected a Dimension Mismatch refusal, got {err}"
    );
}

fn create_line_manifold_w() -> SimplicialManifold<f64, f64> {
    let points = CausalTensor::new(vec![0.0, 0.0, 1.0, 0.0], vec![2, 2]).unwrap();
    let point_cloud =
        PointCloud::new(points, CausalTensor::new(vec![0.0; 2], vec![2]).unwrap(), 0).unwrap();
    let complex = point_cloud.triangulate(1.1).unwrap();
    let num = complex.total_simplices();
    Manifold::new(
        complex,
        CausalTensor::new(vec![0.0; num], vec![num]).unwrap(),
        0,
    )
    .unwrap()
}

#[test]
fn test_wrapper_strain_full_error_propagation() {
    // Mismatched manifolds -> shape mismatch in kernel, exercising the Err
    // branch of foppl_von_karman_strain wrapper (wrappers.rs:142).
    let u_man = create_flat_manifold(); // 3 vertices
    let w_man = create_line_manifold_w(); // 2 vertices
    let e = Stiffness::<f64>::new(100.0).unwrap();
    let nu = Ratio::new(0.3).unwrap();

    let effect = foppl_von_karman_strain::<f64>(&u_man, &w_man, e, nu);
    // A wrapper forwards its kernel's refusal through a `CausalityError`, which keeps the
    // `PhysicsError` text. Asserting the text is how the *reason* stays pinned once the
    // variant itself is erased by the effect channel.
    let err = effect.error().expect("the call must fail");
    assert!(
        err.to_string().contains("Dimension Mismatch"),
        "expected a Dimension Mismatch refusal, got {err}"
    );
}

#[test]
fn test_wrapper_ginzburg_error_propagation() {
    // Metric mismatch between gradient and vector potential -> kernel error,
    // exercising the Err branch of ginzburg_landau_free_energy wrapper
    // (wrappers.rs:166).
    let psi = OrderParameter::new(Complex::new(1.0, 0.0));
    let grad = CausalMultiVector::new(vec![0.0; 4], Metric::Euclidean(2)).unwrap();
    let grad_c =
        deep_causality_multivector::CausalMultiVectorWitness::fmap(grad, |x| Complex::new(x, 0.0));

    // Vector potential in a different metric.
    let a_field = CausalMultiVector::new(vec![0.0; 8], Metric::Euclidean(3)).unwrap();
    let vector_potential = VectorPotential::new(a_field);

    let effect =
        ginzburg_landau_free_energy::<f64>(psi, -1.0, 1.0, &grad_c, Some(&vector_potential));
    // A wrapper forwards its kernel's refusal through a `CausalityError`, which keeps the
    // `PhysicsError` text. Asserting the text is how the *reason* stays pinned once the
    // variant itself is erased by the effect channel.
    let err = effect.error().expect("the call must fail");
    assert!(
        err.to_string().contains("Dimension Mismatch"),
        "expected a Dimension Mismatch refusal, got {err}"
    );
}
