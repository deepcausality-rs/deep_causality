/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_physics::{
    AmountOfSubstance, HalfLife, Mass, PhysicsErrorEnum, Time, binding_energy_kernel,
    radioactive_decay_kernel,
};

// =============================================================================
// radioactive_decay_kernel Tests
// =============================================================================

#[test]
fn test_radioactive_decay_kernel_valid() {
    // N(t) = N0 × (1/2)^(t/t_half)
    let n0 = AmountOfSubstance::<f64>::new(1000.0).unwrap();
    let half_life = HalfLife::<f64>::new(5730.0).unwrap(); // C-14 half-life in years (approx)
    let time = Time::<f64>::new(5730.0).unwrap(); // One half-life

    let result = radioactive_decay_kernel(&n0, &half_life, &time);
    assert!(result.is_ok());

    let n_t = result.unwrap();
    // After one half-life, should have exactly half
    assert!(
        (n_t.value() - 500.0).abs() < 1e-10,
        "After one half-life, N should be N0/2. Got {}",
        n_t.value()
    );
}

#[test]
fn test_radioactive_decay_two_half_lives() {
    let n0 = AmountOfSubstance::<f64>::new(1000.0).unwrap();
    let half_life = HalfLife::<f64>::new(100.0).unwrap();
    let time = Time::<f64>::new(200.0).unwrap(); // Two half-lives

    let result = radioactive_decay_kernel(&n0, &half_life, &time);
    assert!(result.is_ok());

    let n_t = result.unwrap();
    // After two half-lives: N = N0 × (1/2)^2 = N0/4
    assert!(
        (n_t.value() - 250.0).abs() < 1e-10,
        "After two half-lives, N should be N0/4. Got {}",
        n_t.value()
    );
}

#[test]
fn test_radioactive_decay_zero_time() {
    let n0 = AmountOfSubstance::<f64>::new(1000.0).unwrap();
    let half_life = HalfLife::<f64>::new(100.0).unwrap();
    let time = Time::<f64>::new(0.0).unwrap();

    let result = radioactive_decay_kernel(&n0, &half_life, &time);
    assert!(result.is_ok());

    let n_t = result.unwrap();
    // At t=0, N = N0
    assert!(
        (n_t.value() - 1000.0).abs() < 1e-10,
        "At t=0, N should equal N0"
    );
}

#[test]
fn test_radioactive_decay_zero_half_life() {
    // Zero half-life is now rejected at construction time
    // This test verifies that HalfLife::<f64>::new(0.0) correctly returns an error
    let half_life_result = HalfLife::<f64>::new(0.0);
    assert!(
        matches!(
            half_life_result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::PhysicalInvariantBroken { .. }
        ),
        "expected a PhysicalInvariantBroken refusal"
    );

    match half_life_result {
        Err(e) => match e.0 {
            deep_causality_physics::PhysicsErrorEnum::PhysicalInvariantBroken(msg) => {
                assert!(msg.contains("positive") || msg.contains("zero"));
            }
            _ => panic!("Expected PhysicalInvariantBroken error, got {:?}", e),
        },
        Ok(_) => panic!("Should return error for zero half-life"),
    }
}

#[test]
fn test_radioactive_decay_zero_half_life_kernel_singularity() {
    // The public HalfLife::new rejects zero, but new_unchecked bypasses that
    // guard, letting us reach the kernel's `Singularity` branch directly
    // (physics.rs: half_life.value() == zero).
    let n0 = AmountOfSubstance::<f64>::new(1000.0).unwrap();
    let half_life = HalfLife::<f64>::new_unchecked(0.0);
    let time = Time::<f64>::new(100.0).unwrap();

    let result = radioactive_decay_kernel(&n0, &half_life, &time);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::Singularity { .. }
        ),
        "expected a Singularity refusal"
    );

    match result {
        Err(e) => match e.0 {
            deep_causality_physics::PhysicsErrorEnum::Singularity(msg) => {
                assert!(msg.contains("half-life"), "unexpected message: {}", msg);
            }
            other => panic!("Expected Singularity error, got {:?}", other),
        },
        Ok(_) => panic!("Expected Singularity error, got Ok"),
    }
}

/// Physics invariant: Decay is monotonically decreasing with time
#[test]
fn test_radioactive_decay_monotonic_decrease() {
    let n0 = AmountOfSubstance::<f64>::new(1000.0).unwrap();
    let half_life = HalfLife::<f64>::new(100.0).unwrap();

    let t1 = Time::<f64>::new(50.0).unwrap();
    let t2 = Time::<f64>::new(100.0).unwrap();
    let t3 = Time::<f64>::new(200.0).unwrap();

    let n1 = radioactive_decay_kernel(&n0, &half_life, &t1).unwrap();
    let n2 = radioactive_decay_kernel(&n0, &half_life, &t2).unwrap();
    let n3 = radioactive_decay_kernel(&n0, &half_life, &t3).unwrap();

    assert!(n1.value() > n2.value(), "N(t1) > N(t2)");
    assert!(n2.value() > n3.value(), "N(t2) > N(t3)");
}

// =============================================================================
// binding_energy_kernel Tests
// =============================================================================

#[test]
fn test_binding_energy_kernel_valid() {
    // E = mc²
    let mass_defect = Mass::<f64>::new(1e-27).unwrap(); // Small mass

    let result = binding_energy_kernel(&mass_defect);
    assert!(result.is_ok());

    let energy = result.unwrap();
    // c^2 = 299792458^2 = 8.9875517873681764e16 m^2/s^2, exact by the definition of the metre.
    assert!(
        (energy.value() - 8.987_551_787_368_177e-11).abs() < 1e-24,
        "got {}",
        energy.value()
    );
}

#[test]
fn test_binding_energy_kernel_zero_mass() {
    let mass_defect = Mass::<f64>::new(0.0).unwrap();

    let result = binding_energy_kernel(&mass_defect);
    assert!(result.is_ok());

    let energy = result.unwrap();
    assert!(
        energy.value().abs() < 1e-10,
        "Zero mass defect → zero binding energy"
    );
}

/// Physics invariant: E = mc² with known value
#[test]
fn test_binding_energy_mc2_formula() {
    // 1 amu ≈ 1.66054e-27 kg
    let one_amu = Mass::<f64>::new(1.66054e-27).unwrap();

    let result = binding_energy_kernel(&one_amu);
    assert!(result.is_ok());

    let energy = result.unwrap();
    // The energy equivalent of the atomic mass unit is 931.49 MeV = 1.4924e-10 J.
    assert!(
        (energy.value() - 1.4924e-10).abs() / 1.4924e-10 < 1e-4,
        "1 amu should carry 1.4924e-10 J (931.49 MeV), got {}",
        energy.value()
    );
}

#[test]
fn test_nuclear_kernels_refuse_a_non_finite_result() {
    let half_life = HalfLife::new(1.0).unwrap();
    for (n, t) in [(f64::NAN, 1.0), (1.0, f64::NAN), (f64::INFINITY, 1.0)] {
        let (n, t) = (AmountOfSubstance::new_unchecked(n), Time::new_unchecked(t));
        assert!(matches!(
            radioactive_decay_kernel(&n, &half_life, &t).unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ));
    }
    assert!(matches!(
        binding_energy_kernel(&Mass::<f64>::new(f64::MAX).unwrap())
            .unwrap_err()
            .0,
        PhysicsErrorEnum::NumericalInstability { .. }
    ));
}

#[test]
fn test_radioactive_decay_of_carbon_14_in_the_iceman() {
    // Ling, Sanny and Moebs, "University Physics," Vol. 3, OpenStax (2016), Example 10.6:
    // with a half-life of 5730 y, 0.80 of the carbon-14 is left after 1844 y.
    let left = radioactive_decay_kernel(
        &AmountOfSubstance::new(1.0).unwrap(),
        &HalfLife::new(5730.0).unwrap(),
        &Time::new(1844.0).unwrap(),
    )
    .unwrap();
    assert!((left.value() - 0.80_f64).abs() < 1e-3, "{left:?}");
}

#[test]
fn test_binding_energy_of_helium_4() {
    // Ling, Sanny and Moebs, "University Physics," Vol. 3, OpenStax (2016), Example 10.3:
    // a mass defect of 0.029281 u is a binding energy of 27.3 MeV, with 1 u = 931.5 MeV / c^2.
    let mev = 1.602176634e-13;
    let u = 931.5 * mev / (299_792_458.0_f64 * 299_792_458.0);
    let energy = binding_energy_kernel(&Mass::new(0.029281 * u).unwrap()).unwrap();
    assert!((energy.value() / mev - 27.3).abs() < 0.05, "{energy:?}");
}

#[test]
fn test_radioactive_decay_refuses_infinite_times() {
    let decay = |n: f64, half_life: f64, t: f64| {
        radioactive_decay_kernel(
            &AmountOfSubstance::new_unchecked(n),
            &HalfLife::new_unchecked(half_life),
            &Time::new_unchecked(t),
        )
    };
    for (half_life, t) in [(f64::INFINITY, 1.0), (1.0, f64::INFINITY)] {
        assert!(matches!(
            decay(1.0, half_life, t).unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ));
    }
}
