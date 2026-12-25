/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use core::fmt::Debug;
use deep_causality_algebra::RealField;
use deep_causality_num::{BFloat16, Float106, FromPrimitive};
use deep_causality_physics::{
    PhysicsErrorEnum, StiffnessTensor, Strain, StressTensor, Temperature, hookes_law_kernel,
    thermal_expansion_kernel, von_mises_stress_kernel,
};
use deep_causality_tensor::CausalTensor;

// =============================================================================
// hookes_law_kernel Tests
// =============================================================================

#[test]
fn test_hookes_law_kernel_valid() {
    // σ_ij = C_ijkl × ε_kl
    let mut stiffness_data = vec![0.0_f64; 81];
    stiffness_data[0] = 1.0;
    let stiffness =
        StiffnessTensor::<f64>::new(CausalTensor::new(stiffness_data, vec![3, 3, 3, 3]).unwrap());
    let strain = Strain::<f64>::new(CausalTensor::new(vec![1.0; 9], vec![3, 3]).unwrap());

    let stress = hookes_law_kernel(&stiffness, &strain).unwrap();

    // sigma_ij = C_ijkl eps_kl. Only C_0000 is non-zero and every strain entry is 1, so
    // sigma_00 = 1 and every other component vanishes. The components are asserted, not only the
    // rank, which any rank-2 output would satisfy whatever the contraction did.
    assert_eq!(stress.inner().num_dim(), 2, "result is rank-2");
    let d: &[f64] = stress.inner().as_slice();
    assert_eq!(d.len(), 9, "3x3 stress tensor");
    assert!((d[0] - 1.0).abs() < 1e-12, "sigma_00 = {}", d[0]);
    for (i, v) in d.iter().enumerate().skip(1) {
        assert!(
            v.abs() < 1e-12,
            "sigma component {i} should vanish, got {v}"
        );
    }
}

#[test]
fn test_hookes_law_is_linear_in_the_strain() {
    // sigma(k eps) = k sigma(eps) for any stiffness tensor. No oracle needed.
    let mut stiffness_data = vec![0.0_f64; 81];
    stiffness_data[0] = 2.0;
    stiffness_data[40] = -1.5;
    let stiffness =
        StiffnessTensor::<f64>::new(CausalTensor::new(stiffness_data, vec![3, 3, 3, 3]).unwrap());
    let eps_base: Vec<f64> = (1..=9).map(|i| i as f64 * 0.25).collect();

    let base = hookes_law_kernel(
        &stiffness,
        &Strain::<f64>::new(CausalTensor::new(eps_base.clone(), vec![3, 3]).unwrap()),
    )
    .unwrap();

    for k in [0.5_f64, 2.0, -3.0] {
        let scaled_eps: Vec<f64> = eps_base.iter().map(|x| x * k).collect();
        let scaled = hookes_law_kernel(
            &stiffness,
            &Strain::<f64>::new(CausalTensor::new(scaled_eps, vec![3, 3]).unwrap()),
        )
        .unwrap();
        let a: &[f64] = base.inner().as_slice();
        let b: &[f64] = scaled.inner().as_slice();
        for (i, (x, y)) in a.iter().zip(b).enumerate() {
            assert!((y - k * x).abs() < 1e-12, "k = {k}, component {i}");
        }
    }
}

#[test]
fn test_hookes_law_kernel_dimension_mismatch_stiffness() {
    // Wrong rank stiffness (rank 2 instead of 4)
    let stiffness =
        StiffnessTensor::<f64>::new(CausalTensor::new(vec![1.0; 9], vec![3, 3]).unwrap());
    let strain = Strain::<f64>::new(CausalTensor::new(vec![1.0; 9], vec![3, 3]).unwrap());

    let result = hookes_law_kernel(&stiffness, &strain);

    match &result.unwrap_err().0 {
        PhysicsErrorEnum::DimensionMismatch(msg) => {
            assert!(msg.contains("Rank 4"));
        }
        _ => panic!("Expected DimensionMismatch error"),
    }
}

#[test]
fn test_hookes_law_kernel_dimension_mismatch_strain() {
    let stiffness =
        StiffnessTensor::<f64>::new(CausalTensor::new(vec![0.0; 81], vec![3, 3, 3, 3]).unwrap());
    let strain = Strain::<f64>::new(CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap());

    let result = hookes_law_kernel(&stiffness, &strain);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

// =============================================================================
// von_mises_stress_kernel Tests
// =============================================================================

#[test]
fn test_von_mises_stress_kernel_valid() {
    let mut stress_data = vec![0.0_f64; 9];
    stress_data[0] = 100e6;
    let stress = StressTensor::<f64>::new(CausalTensor::new(stress_data, vec![3, 3]).unwrap());

    let result = von_mises_stress_kernel(&stress);
    assert!(result.is_ok());

    // The von Mises stress of a uniaxial state is the axial stress.
    let vm_stress = result.unwrap();
    assert!((vm_stress.value() - 100e6).abs() < 1e-6);
}

#[test]
fn test_von_mises_stress_kernel_hydrostatic() {
    let p = 50e6_f64;
    let stress = StressTensor::<f64>::new(
        CausalTensor::new(vec![p, 0.0, 0.0, 0.0, p, 0.0, 0.0, 0.0, p], vec![3, 3]).unwrap(),
    );

    let result = von_mises_stress_kernel(&stress);
    assert!(result.is_ok());

    let vm_stress = result.unwrap();
    assert!(
        vm_stress.value().abs() < 1e-6,
        "Hydrostatic stress should give near-zero Von Mises stress, got {}",
        vm_stress.value()
    );
}

#[test]
fn test_von_mises_stress_kernel_dimension_error() {
    let stress = StressTensor::<f64>::new(CausalTensor::new(vec![1.0; 4], vec![2, 2]).unwrap());

    let result = von_mises_stress_kernel(&stress);

    match &result.unwrap_err().0 {
        PhysicsErrorEnum::DimensionMismatch(msg) => {
            assert!(msg.contains("3x3"));
        }
        _ => panic!("Expected DimensionMismatch error"),
    }
}

#[test]
fn test_von_mises_stress_kernel_rank_error() {
    let stress = StressTensor::<f64>::new(CausalTensor::new(vec![0.0; 27], vec![3, 3, 3]).unwrap());
    let result = von_mises_stress_kernel(&stress);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_von_mises_stress_kernel_shape_error() {
    let stress = StressTensor::<f64>::new(CausalTensor::new(vec![0.0; 12], vec![3, 4]).unwrap());
    let result = von_mises_stress_kernel(&stress);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

// =============================================================================
// thermal_expansion_kernel Tests
// =============================================================================

#[test]
fn test_thermal_expansion_kernel_valid() {
    let alpha: f64 = 12e-6;
    let delta_temp = Temperature::<f64>::new(100.0).unwrap();

    let result = thermal_expansion_kernel(alpha, delta_temp);
    assert!(result.is_ok());

    let strain = result.unwrap();
    assert_eq!(strain.shape(), vec![3, 3]);

    let expected = alpha * 100.0;
    assert!(
        (strain.data()[0] - expected).abs() < 1e-15,
        "Expected diagonal strain {}, got {}",
        expected,
        strain.data()[0]
    );
}

#[test]
fn test_thermal_expansion_kernel_zero_temp() {
    let alpha: f64 = 12e-6;
    let delta_temp = Temperature::<f64>::new(0.0).unwrap();

    let result = thermal_expansion_kernel(alpha, delta_temp);
    assert!(result.is_ok());

    let strain = result.unwrap();
    assert!(
        strain.data()[0].abs() < 1e-15,
        "Zero ΔT should give zero strain"
    );
}

fn check_isotropic_hooke<R: RealField + FromPrimitive + Debug + Default>() {
    // C_ijkl = L d_ij d_kl + M (d_ik d_jl + d_il d_jk) gives sigma = L tr(eps) I + 2 M eps for a
    // symmetric strain. L = 3, M = 2.
    let r = |x: f64| R::from_f64(x).unwrap();
    let d = |a: usize, b: usize| if a == b { 1.0 } else { 0.0 };
    let mut c = Vec::with_capacity(81);
    for i in 0..3 {
        for j in 0..3 {
            for k in 0..3 {
                for l in 0..3 {
                    c.push(r(
                        3.0 * d(i, j) * d(k, l) + 2.0 * (d(i, k) * d(j, l) + d(i, l) * d(j, k))
                    ));
                }
            }
        }
    }
    let eps = [1.0, 4.0, -2.0, 4.0, 2.0, 5.0, -2.0, 5.0, -6.0];
    let stress = hookes_law_kernel(
        &StiffnessTensor::new(CausalTensor::new(c, vec![3, 3, 3, 3]).unwrap()),
        &Strain::new(CausalTensor::new(eps.map(r).to_vec(), vec![3, 3]).unwrap()),
    )
    .unwrap();
    // tr(eps) = -3, so sigma = -9 I + 4 eps.
    let want = [-5.0, 16.0, -8.0, 16.0, -1.0, 20.0, -8.0, 20.0, -33.0];
    assert_eq!(stress.inner().shape(), &[3, 3]);
    assert_eq!(stress.inner().as_slice(), want.map(r));
}

#[test]
fn test_hookes_law_for_an_isotropic_solid() {
    check_isotropic_hooke::<BFloat16>();
    check_isotropic_hooke::<f32>();
    check_isotropic_hooke::<f64>();
    check_isotropic_hooke::<Float106>();
}

#[test]
fn test_hookes_law_contracts_the_last_index_pair() {
    // C_ijkl = 27 i + 9 j + 3 k + l has no symmetry, so with eps_01 = 1 alone
    // sigma_ij = C_ij01 = 27 i + 9 j + 1.
    let c = (0..81).map(f64::from).collect();
    let mut eps = vec![0.0; 9];
    eps[1] = 1.0;
    let stress = hookes_law_kernel(
        &StiffnessTensor::new(CausalTensor::new(c, vec![3, 3, 3, 3]).unwrap()),
        &Strain::new(CausalTensor::new(eps, vec![3, 3]).unwrap()),
    )
    .unwrap();
    let want: Vec<f64> = (0..9).map(|ij| 9.0 * f64::from(ij) + 1.0).collect();
    assert_eq!(stress.inner().as_slice(), want);
}

fn check_von_mises<R: RealField + FromPrimitive + Debug + Default>() {
    // sigma_vm^2 = [(xx - yy)^2 + (yy - zz)^2 + (zz - xx)^2] / 2 + 3 (xy^2 + yz^2 + zx^2).
    // (5, 3, -2; 3, -1, 4; -2, 4, 7): (36 + 64 + 4) / 2 + 3 (9 + 16 + 4) = 139.
    // Pure shear t = 6 alone: sqrt(3) t.
    let r = |x: f64| R::from_f64(x).unwrap();
    for (s, squared) in [
        ([5.0, 3.0, -2.0, 3.0, -1.0, 4.0, -2.0, 4.0, 7.0], 139.0),
        ([0.0, 6.0, 0.0, 6.0, 0.0, 0.0, 0.0, 0.0, 0.0], 108.0),
    ] {
        let stress = StressTensor::new(CausalTensor::new(s.map(r).to_vec(), vec![3, 3]).unwrap());
        let vm = von_mises_stress_kernel(&stress).unwrap().value();
        let want = r(squared).sqrt();
        assert!(
            (vm - want).abs() <= want * R::epsilon() * r(8.0),
            "{vm:?}, expected {want:?}"
        );
    }
}

#[test]
fn test_von_mises_stress_of_a_general_state() {
    check_von_mises::<BFloat16>();
    check_von_mises::<f32>();
    check_von_mises::<f64>();
    check_von_mises::<Float106>();
}

#[test]
fn test_materials_kernels_refuse_a_non_finite_result() {
    let mut s = vec![0.0; 9];
    s[1] = f64::NAN;
    let stress = StressTensor::new(CausalTensor::new(s.clone(), vec![3, 3]).unwrap());
    let stiffness = StiffnessTensor::new(CausalTensor::new(vec![1.0; 81], vec![3; 4]).unwrap());
    let strain = Strain::new(CausalTensor::new(s, vec![3, 3]).unwrap());
    for err in [
        von_mises_stress_kernel(&stress).unwrap_err(),
        hookes_law_kernel(&stiffness, &strain).unwrap_err(),
        thermal_expansion_kernel(f64::INFINITY, Temperature::new(1.0).unwrap()).unwrap_err(),
    ] {
        assert!(matches!(
            err.0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ));
    }
}
