/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_physics::{
    AmountOfSubstance, Energy, PhysicsErrorEnum, Pressure, Temperature, Volume,
    boltzmann_factor_kernel, carnot_efficiency_kernel, heat_capacity_kernel, ideal_gas_law_kernel,
    partition_function_kernel, shannon_entropy_bits_kernel,
};
use deep_causality_tensor::CausalTensor;

// =============================================================================
// ideal_gas_law_kernel Tests
// =============================================================================

#[test]
fn test_ideal_gas_law_kernel_valid() {
    // The molar volume of an ideal gas at 273.15 K and 101325 Pa is 22.413969545e-3 m³/mol, and
    // the molar gas constant is 8.314462618 J/(mol·K) (CODATA 2018). Three moles fill three
    // molar volumes.
    let p = Pressure::<f64>::new(101_325.0).unwrap();
    let v = Volume::<f64>::new(3.0 * 22.413_969_545e-3).unwrap();
    let n = AmountOfSubstance::<f64>::new(3.0).unwrap();
    let t = Temperature::<f64>::new(273.15).unwrap();

    let r = ideal_gas_law_kernel(p, v, n, t).unwrap();
    assert!((r - 8.314_462_618).abs() < 1e-8, "R = {r}");
}

#[test]
fn test_ideal_gas_law_kernel_zero_temperature_error() {
    let err = ideal_gas_law_kernel(
        Pressure::<f64>::new(100.0).unwrap(),
        Volume::<f64>::new(1.0).unwrap(),
        AmountOfSubstance::<f64>::new(1.0).unwrap(),
        Temperature::<f64>::new(0.0).unwrap(),
    )
    .unwrap_err();
    assert!(
        matches!(&err.0, PhysicsErrorEnum::Singularity(m) if m.contains("zero temp")),
        "{err:?}"
    );
}

#[test]
fn test_ideal_gas_law_kernel_zero_moles_error() {
    let p = Pressure::<f64>::new(100.0).unwrap();
    let v = Volume::<f64>::new(1.0).unwrap();
    let n = AmountOfSubstance::<f64>::new(0.0).unwrap();
    let t = Temperature::<f64>::new(300.0).unwrap();

    let result = ideal_gas_law_kernel(p, v, n, t);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::Singularity { .. }
        ),
        "expected a Singularity refusal"
    );
}

// =============================================================================
// carnot_efficiency_kernel Tests
// =============================================================================

#[test]
fn test_carnot_efficiency_kernel_valid() {
    // η = 1 - Tc/Th
    let th = Temperature::<f64>::new(500.0).unwrap();
    let tc = Temperature::<f64>::new(300.0).unwrap();

    let result = carnot_efficiency_kernel(th, tc);
    assert!(result.is_ok());

    let eff = result.unwrap();
    // η = 1 - 300/500 = 0.4
    assert!((eff - 0.4).abs() < 1e-10, "Expected 0.4, got {}", eff);
}

#[test]
fn test_carnot_efficiency_is_one_against_a_reservoir_at_absolute_zero() {
    let th = Temperature::<f64>::new(500.0).unwrap();
    let tc = Temperature::<f64>::new(0.0).unwrap();
    assert_eq!(carnot_efficiency_kernel(th, tc).unwrap(), 1.0);
}

#[test]
fn test_carnot_efficiency_kernel_cold_ge_hot_error() {
    let th = Temperature::<f64>::new(300.0).unwrap();
    let tc = Temperature::<f64>::new(300.0).unwrap();

    let result = carnot_efficiency_kernel(th, tc);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

// =============================================================================
// boltzmann_factor_kernel Tests
// =============================================================================

#[test]
fn test_boltzmann_factor_kernel_ground_state() {
    // E=0 => factor = 1
    let e = Energy::<f64>::new(0.0).unwrap();
    let t = Temperature::<f64>::new(300.0).unwrap();
    assert_eq!(boltzmann_factor_kernel(e, t).unwrap().value(), 1.0);
}

#[test]
fn test_boltzmann_factor_of_an_excited_state() {
    // exp(-1e-20/(k_B·300)) in 40-digit decimal arithmetic.
    let e = Energy::<f64>::new(1.0e-20).unwrap();
    let t = Temperature::<f64>::new(300.0).unwrap();
    let factor = boltzmann_factor_kernel(e, t).unwrap().value();
    assert!(
        (factor - 8.942_781_590_258_943e-2).abs() < 1e-15,
        "{factor}"
    );
}

#[test]
fn test_boltzmann_factor_below_the_ground_state_is_an_error() {
    let e = Energy::<f64>::new(-1.0e-21).unwrap();
    let t = Temperature::<f64>::new(300.0).unwrap();
    let err = boltzmann_factor_kernel(e, t).unwrap_err();
    assert!(
        matches!(err.0, PhysicsErrorEnum::NormalizationError(_)),
        "{err:?}"
    );
}

// =============================================================================
// shannon_entropy_bits_kernel Tests
// =============================================================================

#[test]
fn test_shannon_entropy_bits_kernel_uniform() {
    // Uniform distribution has max entropy
    let probs: CausalTensor<f64> =
        CausalTensor::new(vec![0.25, 0.25, 0.25, 0.25], vec![4]).unwrap();

    let result = shannon_entropy_bits_kernel(&probs);
    assert!(result.is_ok());

    let h = result.unwrap();
    // Four equiprobable outcomes carry log2(4) = 2 bits.
    assert!((h - 2.0).abs() < 1e-14, "Expected 2 bits, got {}", h);
}

#[test]
fn test_shannon_entropy_bits_kernel_does_not_renormalise_its_input() {
    // The kernel's contract is `Normalisation::None`: the caller states that the input is a
    // distribution, and the kernel measures what it is given. Pinned because every other fixture in
    // this file already sums to one, where normalising and not normalising are the same operation —
    // so nothing here could tell a `BySum` delegation from a `None` one.
    //
    // `p = (0.5, 0.25)` sums to 0.75. Measured as given:
    //   H = −(0.5·log₂0.5 + 0.25·log₂0.25) = −(0.5·(−1) + 0.25·(−2)) = 0.5 + 0.5 = 1 bit exactly.
    // Normalised first it would be (2/3, 1/3), whose entropy is 0.9183 bits — a different number,
    // and a different claim about the caller's data.
    let probs: CausalTensor<f64> = CausalTensor::new(vec![0.5, 0.25], vec![2]).unwrap();
    let h = shannon_entropy_bits_kernel(&probs).expect("a sub-unit sum is not an error here");
    assert!((h - 1.0).abs() < 1e-15, "expected exactly 1 bit, got {h}");
}

#[test]
fn test_shannon_entropy_bits_kernel_counts_a_probability_far_below_epsilon() {
    // The other half of the config: `ZeroPolicy::SkipZero` skips an entry that is **exactly** zero
    // and nothing else. A threshold policy — `SkipBelow(ε)`, which the SURD path deliberately does
    // use — would drop this entry and report zero, and no other fixture in this file has an entry
    // between zero and ε to tell the two apart.
    //
    // p = (1, 1e-20): the first term is −1·log₂1 = 0, so the whole entropy is the second,
    // −1e-20·log₂(1e-20) = 1e-20 · 66.44 ≈ 6.64e-19. Small, but not zero — and it is the answer.
    let probs: CausalTensor<f64> = CausalTensor::new(vec![1.0, 1e-20], vec![2]).unwrap();
    let h = shannon_entropy_bits_kernel(&probs).expect("a tiny positive probability is admissible");
    assert!(h > 0.0, "a positive probability must contribute, got {h}");
    assert!(
        (h - 6.6438e-19).abs() < 1e-22,
        "expected about 6.644e-19 bits, got {h}"
    );
}

// =============================================================================
// heat_capacity_kernel Tests
// =============================================================================

#[test]
fn test_heat_capacity_kernel_valid() {
    let de = Energy::<f64>::new(100.0).unwrap();
    let dt = Temperature::<f64>::new(10.0).unwrap();

    let result = heat_capacity_kernel(de, dt);
    assert!(result.is_ok());

    let c = result.unwrap();
    assert!((c - 10.0).abs() < 1e-10);
}

#[test]
fn test_heat_capacity_kernel_zero_dt_error() {
    let de = Energy::<f64>::new(100.0).unwrap();
    let dt = Temperature::<f64>::new(0.0).unwrap();

    let result = heat_capacity_kernel(de, dt);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

// =============================================================================
// partition_function_kernel Tests
// =============================================================================

#[test]
fn test_partition_function_kernel_valid() {
    // Z = 1 + exp(-1e-21/(k_B·300)) + exp(-2e-21/(k_B·300)), evaluated in 40-digit decimal
    // arithmetic with k_B = 1.380649e-23 J/K.
    let energies = CausalTensor::new(vec![0.0, 1e-21, 2e-21], vec![3]).unwrap();
    let t = Temperature::<f64>::new(300.0).unwrap();
    let z = partition_function_kernel(&energies, t).unwrap();
    assert!((z - 2.402_515_239_743_835_6).abs() < 1e-14, "Z = {z}");
}

#[test]
fn test_partition_function_of_unrepresentable_terms_is_an_error() {
    // -E/(k_B·T) is ±724 here. exp(724) and exp(-1449) lie outside the f64 range, so neither sum
    // is a number that the kernel can return.
    let t = Temperature::<f64>::new(1.0).unwrap();
    for (energy, message) in [(-1.0e-20, "Non-finite"), (2.0e-20, "is zero")] {
        let energies = CausalTensor::new(vec![energy], vec![1]).unwrap();
        let err = partition_function_kernel(&energies, t).unwrap_err();
        assert!(
            matches!(&err.0, PhysicsErrorEnum::NumericalInstability(m) if m.contains(message)),
            "E = {energy:e}: {err:?}"
        );
    }
}

#[test]
fn test_partition_function_without_energies_is_an_error() {
    let energies: CausalTensor<f64> = CausalTensor::new(vec![], vec![0]).unwrap();
    let err =
        partition_function_kernel(&energies, Temperature::<f64>::new(300.0).unwrap()).unwrap_err();
    assert!(
        matches!(&err.0, PhysicsErrorEnum::NumericalInstability(m) if m.contains("no energies")),
        "{err:?}"
    );
}

#[test]
fn test_boltzmann_factors_are_the_terms_of_the_partition_function() {
    let t = Temperature::<f32>::new(300.0).unwrap();
    let levels = [0.0_f32, 1e-21, 2e-21, 5e-20];
    let sum: f32 = levels
        .iter()
        .map(|&e| {
            boltzmann_factor_kernel(Energy::new(e).unwrap(), t)
                .unwrap()
                .value()
        })
        .sum();
    let z = partition_function_kernel(&CausalTensor::new(levels.to_vec(), vec![4]).unwrap(), t)
        .unwrap();
    assert!(
        (z - sum).abs() < 1e-6 * z,
        "Z = {z}, sum of factors = {sum}"
    );
}

#[test]
fn test_partition_function_kernel_error() {
    let energies = CausalTensor::new(vec![0.0], vec![1]).unwrap();
    let t = Temperature::<f64>::new(0.0).unwrap(); // T=0 error

    let result = partition_function_kernel(&energies, t);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::ZeroKelvinViolation
        ),
        "expected a ZeroKelvinViolation refusal"
    );
}

// =============================================================================
// boltzmann_factor_kernel Tests (Error Case)
// =============================================================================

#[test]
fn test_boltzmann_factor_kernel_error() {
    let e = Energy::<f64>::new(0.0).unwrap();
    let t = Temperature::<f64>::new(0.0).unwrap(); // T=0 error

    let result = boltzmann_factor_kernel(e, t);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::ZeroKelvinViolation
        ),
        "expected a ZeroKelvinViolation refusal"
    );
}

// =============================================================================
// shannon_entropy_bits_kernel Tests (Error Case)
// =============================================================================

#[test]
fn test_shannon_entropy_bits_kernel_error() {
    // Negative probability
    let probs = CausalTensor::new(vec![0.5, -0.1], vec![2]).unwrap();
    let result = shannon_entropy_bits_kernel(&probs);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NormalizationError { .. }
        ),
        "expected a NormalizationError refusal"
    );

    // Empty tensor
    let empty_probs: CausalTensor<f64> = CausalTensor::new(vec![], vec![0]).unwrap();
    let result_empty = shannon_entropy_bits_kernel(&empty_probs);
    assert!(
        matches!(
            result_empty.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

// =============================================================================
// heat_diffusion_kernel Tests
// =============================================================================
use deep_causality_physics::heat_diffusion_kernel;
use deep_causality_topology::{Manifold, PointCloud, ReggeGeometry, SimplicialManifold};

// Helper to create a simple manifold for heat diffusion (Vertices only for 0-form)
// Using same structure as creating a simple manifold in other tests
fn create_temp_manifold() -> SimplicialManifold<f64, f64> {
    let points = CausalTensor::new(
        vec![
            0.0,
            0.0, // v0
            1.0,
            0.0, // v1
            0.5,
            3.0_f64.sqrt() / 2.0, // v2
        ],
        vec![3, 2],
    )
    .unwrap();
    let point_cloud =
        PointCloud::new(points, CausalTensor::new(vec![0.0; 3], vec![3]).unwrap(), 0).unwrap();
    let complex = point_cloud.triangulate(1.1).unwrap();
    let num_simplices = complex.total_simplices();
    let num_edges = complex.skeletons()[1].simplices().len();
    // Initialize with dummy temp data
    let initial_data = vec![300.0; num_simplices];
    let metric =
        ReggeGeometry::new(CausalTensor::new(vec![1.0; num_edges], vec![num_edges]).unwrap());
    Manifold::with_metric(
        complex,
        CausalTensor::new(initial_data, vec![num_simplices]).unwrap(),
        Some(metric),
        0,
    )
    .unwrap()
}

#[test]
fn test_heat_diffusion_flows_from_the_hot_vertex_to_its_neighbours() {
    // On an equilateral triangle of unit edge, each vertex has the dual area A/3 = √3/12 and each
    // edge the dual length √3/6, so (Δu)_i = 2·Σ_j (u_i − u_j). A hot vertex of height 1 gives
    // Δu = (4, −2, −2), and du/dt = −α·Δu.
    let mut manifold = create_temp_manifold();
    let mut field = vec![0.0; manifold.data().len()];
    field[0] = 1.0;
    let shape = vec![field.len()];
    manifold = Manifold::with_metric(
        manifold.complex().clone(),
        CausalTensor::new(field, shape).unwrap(),
        manifold.metric().cloned(),
        0,
    )
    .unwrap();
    let rate = heat_diffusion_kernel(&manifold, 0.5).unwrap();
    assert_eq!(rate.len(), 3);
    for (got, want) in rate.as_slice().iter().zip([-2.0, 1.0, 1.0]) {
        assert!((got - want).abs() < 1e-12, "{:?}", rate.as_slice());
    }
}

#[test]
fn test_heat_diffusion_of_a_uniform_field_is_zero() {
    let rate = heat_diffusion_kernel(&create_temp_manifold(), 0.5).unwrap();
    assert!(rate.as_slice().iter().all(|r| r.abs() < 1e-10));
}

#[test]
fn test_heat_diffusion_accepts_a_zero_diffusivity() {
    let rate = heat_diffusion_kernel(&create_temp_manifold(), 0.0).unwrap();
    assert!(rate.as_slice().iter().all(|r| *r == 0.0));
}

#[test]
fn test_heat_diffusion_refuses_a_non_finite_diffusivity() {
    let manifold = create_temp_manifold();
    for diffusivity in [f64::NAN, f64::INFINITY] {
        let err = heat_diffusion_kernel(&manifold, diffusivity).unwrap_err();
        assert!(
            matches!(&err.0, PhysicsErrorEnum::PhysicalInvariantBroken(m) if m.contains("finite")),
            "{err:?}"
        );
    }
}

#[test]
fn test_heat_diffusion_kernel_negative_diffusivity_error() {
    let manifold = create_temp_manifold();
    let diffusivity = -0.5; // Invalid
    let result = heat_diffusion_kernel(&manifold, diffusivity);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );
}

#[test]
fn test_heat_diffusion_refuses_a_triangle_without_a_metric() {
    let points = CausalTensor::new(vec![0.0, 0.0, 1.0, 0.0, 0.5, 0.866], vec![3, 2]).unwrap();
    let complex = PointCloud::new(points, CausalTensor::new(vec![0.0; 3], vec![3]).unwrap(), 0)
        .unwrap()
        .triangulate(1.1)
        .unwrap();
    let n = complex.total_simplices();
    let bare: SimplicialManifold<f64, f64> = Manifold::new(
        complex,
        CausalTensor::new(vec![1.0; n], vec![n]).unwrap(),
        0,
    )
    .unwrap();
    let err = heat_diffusion_kernel(&bare, 1.0).unwrap_err();
    assert!(
        matches!(&err.0, PhysicsErrorEnum::CalculationError(m) if m.contains("with_metric")),
        "{err:?}"
    );
}

#[test]
fn test_partition_function_refuses_a_non_finite_energy() {
    // exp(−β·∞) = 0, so the sum over [∞, 0] would be 1.
    let t = Temperature::<f64>::new(300.0).unwrap();
    for bad in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
        let energies = CausalTensor::new(vec![bad, 0.0], vec![2]).unwrap();
        let err = partition_function_kernel(&energies, t).unwrap_err();
        assert!(
            matches!(&err.0, PhysicsErrorEnum::PhysicalInvariantBroken(m) if m.contains("energies must be finite")),
            "{err:?}"
        );
    }
}

#[test]
fn test_thermodynamic_kernels_refuse_non_finite_inputs() {
    let t = Temperature::<f64>::new(300.0).unwrap();
    let e = Energy::<f64>::new(1.0e-21).unwrap();
    let p = Pressure::<f64>::new(1.0e5).unwrap();
    let v = Volume::<f64>::new(1.0).unwrap();
    let n = AmountOfSubstance::<f64>::new(1.0).unwrap();
    let levels = CausalTensor::new(vec![0.0, 1.0e-21], vec![2]).unwrap();
    for bad in [f64::INFINITY, f64::NAN] {
        let bad_t = Temperature::new_unchecked(bad);
        for (what, err) in [
            (
                "Boltzmann, E",
                boltzmann_factor_kernel(Energy::new_unchecked(bad), t).unwrap_err(),
            ),
            (
                "Boltzmann, T",
                boltzmann_factor_kernel(e, bad_t).unwrap_err(),
            ),
            (
                "partition, T",
                partition_function_kernel(&levels, bad_t).unwrap_err(),
            ),
            (
                "Carnot, T_H",
                carnot_efficiency_kernel(bad_t, t).unwrap_err(),
            ),
            (
                "Carnot, T_C",
                carnot_efficiency_kernel(t, bad_t).unwrap_err(),
            ),
            (
                "heat capacity, dT",
                heat_capacity_kernel(e, bad_t).unwrap_err(),
            ),
            (
                "heat capacity, dE",
                heat_capacity_kernel(Energy::new_unchecked(bad), t).unwrap_err(),
            ),
            (
                "gas constant, T",
                ideal_gas_law_kernel(p, v, n, bad_t).unwrap_err(),
            ),
            (
                "gas constant, p",
                ideal_gas_law_kernel(Pressure::new_unchecked(bad), v, n, t).unwrap_err(),
            ),
        ] {
            assert!(
                matches!(&err.0, PhysicsErrorEnum::PhysicalInvariantBroken(m)
                    if m.contains("not finite")),
                "{what}: {err:?}"
            );
        }
    }
}

#[test]
fn test_boltzmann_factor_refuses_an_overflowing_inverse_temperature() {
    // k_B·T = 1.4e-39 J at 1e-16 K, so 1/(k_B·T) is above the range of f32.
    let t = Temperature::<f32>::new(1.0e-16).unwrap();
    let err = boltzmann_factor_kernel(Energy::new(1.0e-30_f32).unwrap(), t).unwrap_err();
    assert!(
        matches!(&err.0, PhysicsErrorEnum::NumericalInstability(m) if m.contains("not finite")),
        "{err:?}"
    );
}

#[test]
fn test_heat_diffusion_refuses_a_non_finite_field() {
    let manifold = create_temp_manifold();
    let mut field = vec![300.0; manifold.data().len()];
    field[0] = f64::NAN;
    let shape = vec![field.len()];
    let manifold = Manifold::with_metric(
        manifold.complex().clone(),
        CausalTensor::new(field, shape).unwrap(),
        manifold.metric().cloned(),
        0,
    )
    .unwrap();
    let err = heat_diffusion_kernel(&manifold, 0.5).unwrap_err();
    assert!(
        matches!(&err.0, PhysicsErrorEnum::PhysicalInvariantBroken(m) if m.contains("not finite")),
        "{err:?}"
    );
}
