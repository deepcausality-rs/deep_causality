/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Comprehensive tests for Electroweak Theory — SU(2)_L × U(1)_Y unified gauge theory.
//!
//! Coverage includes:
//! - Physical constants and coupling relations
//! - Symmetry breaking (T-5: Higgs mechanism, VEV, potential minimum)
//! - Goldstone theorem verification (T-6: 3 eaten bosons)
//! - Gauge boson mixing (photon/Z extraction)
//! - Mass generation and ρ-parameter
//! - Cross-section calculations

use deep_causality_algebra::RealField;
use deep_causality_num::{BFloat16, Float106, FromPrimitive};
use deep_causality_physics::theories::{ElectroweakField, ElectroweakOps, ElectroweakParams};
use deep_causality_physics::{
    ALPHA_EM, EM_COUPLING, FERMI_CONSTANT, HIGGS_MASS, HIGGS_VEV, PhysicsErrorEnum, SIN2_THETA_W,
    TOP_MASS, Z_MASS,
};
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    BaseTopology, GaugeField, Manifold, Simplex, SimplicialComplexBuilder,
};

// ============================================================================
// Test Helpers
// ============================================================================

fn create_electroweak_field() -> ElectroweakField<f64> {
    let mut builder = SimplicialComplexBuilder::new(0);
    let _ = builder.add_simplex(Simplex::new(vec![0]));
    let complex = builder.build().expect("Failed to build complex");
    let data = CausalTensor::new(vec![0.0], vec![1]).unwrap();
    let base = Manifold::new(complex, data, 0).expect("Failed to create manifold");

    // Electroweak: SU(2)×U(1), spacetime_dim=4, lie_algebra_dim=4
    let num_points = base.len();
    let conn = CausalTensor::zeros(&[num_points, 4, 4]);

    // Use constructor from ElectroweakOps specifically for convention compliance
    ElectroweakField::new_field(base, conn).expect("Failed to create ElectroweakField")
}

// ============================================================================
// Physical Constants Tests
// ============================================================================

#[test]
fn test_fine_structure_constant() {
    // α ≈ 1/137
    assert!((ALPHA_EM - 1.0 / 137.0).abs() < 1e-3, "α should be ≈ 1/137");
}

#[test]
fn test_em_coupling() {
    // e = √(4πα) ≈ 0.303
    let computed_e = (4.0 * std::f64::consts::PI * ALPHA_EM).sqrt();
    assert!(
        (EM_COUPLING - computed_e).abs() < 1e-3,
        "e = {} should satisfy e = √(4πα) = {}",
        EM_COUPLING,
        computed_e
    );
}

#[test]
fn test_higgs_mass() {
    // M_H ≈ 125 GeV
    const {
        assert!(HIGGS_MASS > 124.0 && HIGGS_MASS < 126.0);
    }
}

#[test]
fn test_top_mass() {
    // m_t ≈ 173 GeV
    const {
        assert!(TOP_MASS > 171.0 && TOP_MASS < 174.0);
    }
}

// ============================================================================
// Coupling Relation Tests
// ============================================================================

#[test]
fn test_coupling_relation_e_equals_g_sin() {
    let params: ElectroweakParams<f64> = ElectroweakParams::standard_model();

    // e = g sin θ_W
    let e = params.em_coupling();
    let g = params.g_coupling();
    let sin = params.sin_theta_w();

    assert!(
        (e - g * sin).abs() < 1e-6,
        "e = {} should equal g sin θ_W = {}",
        e,
        g * sin
    );
}

#[test]
fn test_coupling_relation_e_equals_gprime_cos() {
    let params: ElectroweakParams<f64> = ElectroweakParams::standard_model();

    // e = g' cos θ_W
    let e = params.em_coupling();
    let g_prime = params.g_prime_coupling();
    let cos = params.cos_theta_w();

    assert!(
        (e - g_prime * cos).abs() < 1e-6,
        "e = {} should equal g' cos θ_W = {}",
        e,
        g_prime * cos
    );
}

#[test]
fn test_tan_theta_relation() {
    let params: ElectroweakParams<f64> = ElectroweakParams::standard_model();

    // tan θ_W = g'/g
    let tan = params.tan_theta_w();
    let g = params.g_coupling();
    let g_prime = params.g_prime_coupling();

    assert!(
        (tan - g_prime / g).abs() < 1e-6,
        "tan θ_W should equal g'/g"
    );
}

// ============================================================================
// Mass Generation Tests
// ============================================================================

/// The tree-level masses follow from `e`, `v` and the angle: `M_W = e v / (2 sin θ)`.
#[test]
fn test_w_mass_computed() {
    let params: ElectroweakParams<f64> = ElectroweakParams::standard_model();
    let expected = EM_COUPLING * HIGGS_VEV / (2.0 * SIN2_THETA_W.sqrt());
    assert!((params.w_mass_computed() - expected).abs() < 1e-12);
}

#[test]
fn test_z_mass_relation() {
    let params: ElectroweakParams<f64> = ElectroweakParams::standard_model();

    // M_Z = M_W / cos θ_W
    let m_w = params.w_mass_computed();
    let m_z = params.z_mass_computed();
    let cos = params.cos_theta_w();

    assert!(
        (m_z - m_w / cos).abs() < 1e-6,
        "M_Z should equal M_W / cos θ_W"
    );
}

#[test]
fn test_fermion_mass() {
    let params: ElectroweakParams<f64> = ElectroweakParams::standard_model();

    // m_f = y_f v / √2
    let y_top = params.top_yukawa();
    let v = params.higgs_vev();
    let m_top = params.fermion_mass(y_top);
    let expected = y_top * v / 2.0_f64.sqrt();

    assert!(
        (m_top - expected).abs() < 1e-6,
        "m_t should equal y_t v / √2"
    );
}

// ============================================================================
// Symmetry Breaking Tests (T-5)
// ============================================================================

/// The minimum lies at `|φ| = v/√2` with the value `-λ v⁴/4 = -M_H² v²/8`, and the curvature of
/// the potential of the canonical field `h = √2 |φ|` there is `M_H²`.
#[test]
fn test_higgs_potential_minimum() {
    let params: ElectroweakParams<f64> = ElectroweakParams::standard_model();
    assert_eq!(params.higgs_potential(0.0), 0.0);
    let potential = |h: f64| params.higgs_potential(h / 2.0_f64.sqrt());
    let v = HIGGS_VEV;
    let depth = -(HIGGS_MASS * v).powi(2) / 8.0;
    assert!((potential(v) / depth - 1.0).abs() < 1e-13);

    let h = 0.1;
    let (above, below) = (potential(v + h), potential(v - h));
    let slope = (above - below) / (2.0 * h);
    assert!((slope / depth).abs() < 1e-7, "{slope}");
    let curvature = (above + below - 2.0 * potential(v)) / (h * h);
    assert!((curvature / HIGGS_MASS.powi(2) - 1.0).abs() < 1e-5);
}

#[test]
fn test_symmetry_breaking_verified_in_each_scalar_type() {
    assert!(ElectroweakParams::<f64>::standard_model().symmetry_breaking_verified());
    assert!(ElectroweakParams::<f32>::standard_model().symmetry_breaking_verified());
    assert!(ElectroweakParams::<BFloat16>::standard_model().symmetry_breaking_verified());
}

#[test]
fn test_higgs_quartic() {
    let params: ElectroweakParams<f64> = ElectroweakParams::standard_model();

    // λ = M_H² / (2v²)
    let lambda = params.higgs_quartic();
    let expected = HIGGS_MASS * HIGGS_MASS / (2.0 * params.higgs_vev().powi(2));

    assert!(
        (lambda - expected).abs() < 1e-6,
        "λ = {} should equal M_H²/(2v²) = {}",
        lambda,
        expected
    );
}

// ============================================================================
// Goldstone Theorem Tests (T-6)
// ============================================================================

#[test]
fn test_goldstone_count() {
    // SU(2)×U(1) → U(1)_EM: 4 - 1 = 3 Goldstones
    assert_eq!(
        ElectroweakParams::<f64>::goldstone_count(),
        3,
        "3 Goldstones eaten by W⁺, W⁻, Z"
    );
}

#[test]
fn test_gauge_boson_masses() {
    let params: ElectroweakParams<f64> = ElectroweakParams::standard_model();

    let (m_w, m_z, m_a) = params.gauge_boson_masses();

    // W and Z massive, photon massless
    assert!(m_w > 70.0 && m_w < 90.0, "M_W should be ~80 GeV");
    assert!(m_z > 80.0 && m_z < 100.0, "M_Z should be ~91 GeV");
    assert!(m_a.abs() < 1e-10, "Photon should be massless");
}

// ============================================================================
// Rho Parameter Tests
// ============================================================================

#[test]
fn test_rho_parameter() {
    let params: ElectroweakParams<f64> = ElectroweakParams::standard_model();

    // At tree level with exact masses, ρ = 1
    // With experimental PDG masses, small deviation expected: ρ ≈ 1.01
    let rho = params.rho_parameter();
    assert!(
        (rho - 1.0).abs() < 0.02,
        "ρ = {} should be ≈ 1 at tree level (within radiative corrections)",
        rho
    );
}

#[test]
fn test_rho_deviation() {
    let params: ElectroweakParams<f64> = ElectroweakParams::standard_model();

    // With PDG masses, deviation is ~1% (radiative corrections)
    let deviation = params.rho_deviation();
    assert!(
        deviation < 0.02,
        "ρ deviation = {} should be < 2%",
        deviation
    );
}

// ============================================================================
// Gauge Boson Mixing Tests
// ============================================================================

/// A field whose neutral components `W³` and `B` have different values in every slot, in the
/// connection and in the field strength.
fn neutral_field(w3: impl Fn(usize) -> f64, b: impl Fn(usize) -> f64) -> ElectroweakField<f64> {
    let slots =
        |count: usize| -> Vec<f64> { (0..count).flat_map(|i| [7.0, -9.0, w3(i), b(i)]).collect() };
    let zero = create_electroweak_field();
    GaugeField::new(
        zero.base().clone(),
        zero.metric(),
        CausalTensor::from_vec(slots(4), &[1, 4, 4]),
        CausalTensor::from_vec(slots(16), &[1, 4, 4, 4]),
    )
    .unwrap()
}

/// The direction `(sin θ, cos θ)` of `(W³, B)` stays unbroken: it is the photon and has no Z part.
#[test]
fn test_the_unbroken_direction_is_the_photon() {
    let (sin, cos) = (SIN2_THETA_W.sqrt(), (1.0 - SIN2_THETA_W).sqrt());
    let field = neutral_field(|i| sin * i as f64, |i| cos * i as f64);
    let (photon, z) = (field.extract_photon().unwrap(), field.extract_z().unwrap());
    assert!(photon.is_abelian());
    assert_eq!(photon.connection().len(), 4);
    assert_eq!(photon.field_strength().len(), 16);
    for (a, z) in [
        (photon.connection(), z.connection()),
        (photon.field_strength(), z.field_strength()),
    ] {
        for (i, (&a, &z)) in a.as_slice().iter().zip(z.as_slice()).enumerate() {
            assert!((a - i as f64).abs() < 1e-14, "photon {i}: {a}");
            assert!(z.abs() < 1e-14, "Z {i}: {z}");
        }
    }
}

/// `Z = cos θ W³ - sin θ B`, so a pure `W³` has a Z part of cos θ and a pure B one of -sin θ.
#[test]
fn test_extract_z_from_each_neutral_field() {
    let (sin, cos) = (SIN2_THETA_W.sqrt(), (1.0 - SIN2_THETA_W).sqrt());
    for (field, expected) in [
        (neutral_field(|_| 1.0, |_| 0.0), cos),
        (neutral_field(|_| 0.0, |_| 1.0), -sin),
    ] {
        let z = field.extract_z().unwrap();
        for value in z
            .connection()
            .as_slice()
            .iter()
            .chain(z.field_strength().as_slice())
        {
            assert!((value - expected).abs() < 1e-15);
        }
    }
}

// ============================================================================
// Cross-Section Tests
// ============================================================================

/// Inverse muon decay on an electron at rest has `σ = 17.23e-42 cm²` for each GeV of the neutrino.
/// At 1 TeV `s = 2 m_e E = 1.022 GeV²`, and 1 pb is 1e-36 cm².
#[test]
fn test_neutrino_electron_cross_section() {
    let params: ElectroweakParams<f64> = ElectroweakParams::standard_model();
    let s: f64 = 2.0 * 0.51099895e-3 * 1000.0;
    let sigma = params.neutrino_electron_cross_section(s.sqrt()).unwrap();
    assert!((sigma / 0.01723 - 1.0).abs() < 1e-3, "{sigma}");
}

#[test]
fn test_cross_sections_refuse_an_energy_without_a_finite_square() {
    let params: ElectroweakParams<f64> = ElectroweakParams::standard_model();
    for energy in [f64::NAN, f64::INFINITY, 1e200] {
        for result in [
            params.neutrino_electron_cross_section(energy),
            params.z_resonance_cross_section(energy, 2.5),
        ] {
            assert!(matches!(
                result.unwrap_err().0,
                PhysicsErrorEnum::NumericalInstability(_)
            ));
        }
    }
}

#[test]
fn test_neutrino_electron_cross_section_invalid() {
    let params: ElectroweakParams<f64> = ElectroweakParams::standard_model();

    let result = params.neutrino_electron_cross_section(-1.0);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

/// The hadronic cross section at the pole was measured at LEP as 41.48 nb. Half a width below it
/// has fallen to about a half.
#[test]
fn test_z_resonance_cross_section() {
    let params = ElectroweakParams::<f64>::standard_model_precision();
    let sigma = |energy: f64| params.z_resonance_cross_section(energy, 2.5).unwrap();
    let peak = sigma(Z_MASS);
    assert!((peak / 41.48 - 1.0).abs() < 0.005, "{peak}");

    let gamma = params.z_total_width_computed();
    for energy in [60.0, Z_MASS - gamma / 2.0, 95.0, 200.0_f64] {
        // The line shape with a width that grows as s, in x = s / M_Z².
        let x = (energy / Z_MASS).powi(2);
        let line = x / ((x - 1.0).powi(2) + (x * gamma / Z_MASS).powi(2));
        let expected = peak * (gamma / Z_MASS).powi(2) * line;
        assert!((sigma(energy) / expected - 1.0).abs() < 1e-12, "{energy}");
    }
    assert!((sigma(Z_MASS - gamma / 2.0) / peak - 0.5).abs() < 0.02);
}

// ============================================================================
// Field Structure Tests
// ============================================================================

#[test]
fn test_electroweak_field_is_non_abelian() {
    let ew = create_electroweak_field();
    assert!(!ew.is_abelian(), "Electroweak should be non-abelian");
}

#[test]
fn test_electroweak_field_west_coast() {
    let ew = create_electroweak_field();
    assert!(
        ew.is_west_coast(),
        "Electroweak should use West Coast signature"
    );
}

// ============================================================================
// ElectroweakParams Coverage Gap Tests
// ============================================================================

#[test]
fn test_with_mixing_angle_zero_error() {
    let result = ElectroweakParams::<f64>::with_mixing_angle(0.0);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_with_mixing_angle_negative_error() {
    let result = ElectroweakParams::<f64>::with_mixing_angle(-0.1);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_with_mixing_angle_one_error() {
    let result = ElectroweakParams::<f64>::with_mixing_angle(1.0);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_with_mixing_angle_greater_than_one_error() {
    let result = ElectroweakParams::<f64>::with_mixing_angle(1.5);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

/// The coupling e does not depend on the angle.
#[test]
fn test_with_mixing_angle_valid() {
    let params = ElectroweakParams::<f64>::with_mixing_angle(0.36).unwrap();
    assert_eq!(params.sin2_theta_w(), 0.36);
    assert_eq!(params.higgs_vev(), HIGGS_VEV);
    assert!((params.g_coupling() * 0.6 - EM_COUPLING).abs() < 1e-15);
    assert!((params.g_prime_coupling() * 0.8 - EM_COUPLING).abs() < 1e-15);
}

#[test]
fn test_with_mixing_angle_nan_error() {
    assert!(matches!(
        ElectroweakParams::with_mixing_angle(f64::NAN)
            .unwrap_err()
            .0,
        PhysicsErrorEnum::DimensionMismatch(_)
    ));
}

#[test]
fn test_rho_parameter_computed() {
    let params: ElectroweakParams<f64> = ElectroweakParams::standard_model();

    // At tree level, ρ_computed should be exactly 1.0 by construction
    let rho = params.rho_parameter_computed();
    assert!(
        (rho - 1.0).abs() < 1e-6,
        "ρ_computed = {} should be 1.0 by construction",
        rho
    );
}

/// `ρ_eff - 1 = 3 G_F m_t² / (8 √2 π²)`, which is 3.1337e-3 for each (100 GeV)².
#[test]
fn test_rho_effective() {
    let params: ElectroweakParams<f64> = ElectroweakParams::standard_model();
    assert_eq!(params.rho_effective(), 1.0);
    let precision = ElectroweakParams::<f64>::standard_model_precision();
    let expected = 1.0 + 3.1337e-3 * (TOP_MASS / 100.0).powi(2);
    assert!((precision.rho_effective() - expected).abs() < 1e-6);
}

#[test]
fn test_corrections_accessor() {
    assert!(
        ElectroweakParams::<f64>::standard_model()
            .corrections()
            .is_none()
    );
    let precision = ElectroweakParams::<f64>::standard_model_precision();
    let c = precision.corrections().unwrap();
    assert_eq!(c.w_mass_corrected, precision.w_mass_computed());
    assert_eq!(1.0 + c.delta_rho, precision.rho_effective());
}

#[test]
fn test_z_resonance_cross_section_negative_energy_error() {
    let params: ElectroweakParams<f64> = ElectroweakParams::standard_model();
    let result = params.z_resonance_cross_section(-10.0, 2.5);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_z_resonance_cross_section_zero_energy_error() {
    let params: ElectroweakParams<f64> = ElectroweakParams::standard_model();
    let result = params.z_resonance_cross_section(0.0, 2.5);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_z_resonance_cross_section_no_singularity_across_sweep() {
    // The Breit-Wigner denominator is (s - M_Z²)² + s²·Γ_Z²/M_Z². For any positive
    // energy this is strictly positive (the second term never vanishes because
    // Γ_Z > 0 and M_Z > 0), so the refusal of a vanishing denominator is unreachable through this public
    // API. This test asserts that invariant: every positive energy, including
    // values extremely close to zero and exactly on the pole, yields Ok(..).
    let params: ElectroweakParams<f64> = ElectroweakParams::standard_model();
    let mz = params.z_mass();

    let energies = [1e-12, 1e-6, 1e-3, 1.0, 50.0, mz, mz + 1e-9, 120.0, 1000.0];
    for &e in energies.iter() {
        let result = params.z_resonance_cross_section(e, 2.5);
        assert!(
            result.is_ok(),
            "Cross section must be finite (no singularity) at energy {}",
            e
        );
        let sigma = result.unwrap();
        assert!(
            sigma.is_finite() && sigma >= 0.0,
            "Cross section at energy {} should be finite and non-negative, got {}",
            e,
            sigma
        );
    }
}

/// The measured partial widths are 83.91 MeV for the electron and 499.0 ± 1.5 MeV for the three
/// neutrinos together.
#[test]
fn test_z_partial_width_fermion() {
    let params = ElectroweakParams::<f64>::standard_model_precision();
    let electron = params.z_partial_width_fermion(false, -0.5, -1.0);
    assert!((electron / 0.08391 - 1.0).abs() < 0.005, "{electron}");
    let invisible = 3.0 * params.z_partial_width_fermion(false, 0.5, 0.0);
    assert!((invisible / 0.499 - 1.0).abs() < 0.01, "{invisible}");
    // Three colours and the QCD factor 1.038 for the same couplings.
    let ratio = params.z_partial_width_fermion(true, -0.5, -1.0) / electron;
    assert!((ratio - 3.114).abs() < 1e-12, "{ratio}");
}

/// The measured widths are 2495.5 ± 2.3 MeV in total and 1744.4 ± 2.0 MeV into hadrons. The
/// leading top correction reproduces them within one percent.
#[test]
fn test_z_total_and_hadronic_width() {
    let params = ElectroweakParams::<f64>::standard_model_precision();
    let total = params.z_total_width_computed();
    assert!((total / 2.4955 - 1.0).abs() < 0.01, "{total}");
    let hadronic = params.z_hadronic_width_computed();
    assert!((hadronic / 1.7444 - 1.0).abs() < 0.01, "{hadronic}");
}

// ============================================================================
// Additional Coverage Tests
// ============================================================================

#[test]
fn test_electroweak_params_new_constructor() {
    // Test the explicit constructor
    let sin2 = 0.23;
    let vev = 246.0;
    let g = 0.65;
    let g_prime = 0.35;

    let params = ElectroweakParams::<f64>::new(sin2, vev, g, g_prime);

    assert!((params.sin2_theta_w() - sin2).abs() < 1e-10);
    assert!((params.higgs_vev() - vev).abs() < 1e-10);
    assert!((params.g_coupling() - g).abs() < 1e-10);
    assert!((params.g_prime_coupling() - g_prime).abs() < 1e-10);
}

#[test]
fn test_z_coupling() {
    let params: ElectroweakParams<f64> = ElectroweakParams::standard_model();

    // g_Z = g / cos(θ_W)
    let g_z = params.z_coupling();
    let g = params.g_coupling();
    let cos = params.cos_theta_w();

    assert!(
        (g_z - g / cos).abs() < 1e-10,
        "g_Z = {} should equal g / cos(θ_W) = {}",
        g_z,
        g / cos
    );

    // g_Z should be larger than g (since cos < 1)
    assert!(g_z > g, "g_Z should be > g");
}

#[test]
fn test_cos2_theta_w() {
    let params: ElectroweakParams<f64> = ElectroweakParams::standard_model();

    // cos²θ_W = 1 - sin²θ_W
    let sin2 = params.sin2_theta_w();
    let cos2 = params.cos2_theta_w();

    assert!(
        (cos2 + sin2 - 1.0).abs() < 1e-10,
        "sin² + cos² should equal 1"
    );

    // cos²θ_W ≈ 0.77 for SM
    assert!(
        cos2 > 0.75 && cos2 < 0.80,
        "cos²θ_W = {} should be ~0.77",
        cos2
    );
}

#[test]
fn test_w_mass_constant() {
    let params: ElectroweakParams<f64> = ElectroweakParams::standard_model();

    // w_mass() returns the PDG constant value
    let m_w = params.w_mass();
    assert!(
        m_w > 80.0 && m_w < 81.0,
        "W mass constant = {} should be ~80.4 GeV",
        m_w
    );
}

#[test]
fn test_z_mass_constant() {
    let params: ElectroweakParams<f64> = ElectroweakParams::standard_model();

    // z_mass() returns the PDG constant value
    let m_z = params.z_mass();
    assert!(
        (m_z - 91.1880).abs() < 0.1,
        "Z mass constant = {} should be ~91.19 GeV",
        m_z
    );
}

#[test]
fn test_top_yukawa() {
    let params: ElectroweakParams<f64> = ElectroweakParams::standard_model();

    // y_t = √2 m_t / v ≈ 1.0
    let y_t = params.top_yukawa();
    let expected = (2.0_f64).sqrt() * TOP_MASS / params.higgs_vev();

    assert!(
        (y_t - expected).abs() < 1e-6,
        "y_t = {} should equal √2 m_t / v = {}",
        y_t,
        expected
    );

    // Top yukawa should be close to 1 (strongly coupled)
    assert!(y_t > 0.9 && y_t < 1.1, "y_t = {} should be ~1.0", y_t);
}

#[test]
fn test_neutrino_electron_cross_section_zero_energy_error() {
    let params: ElectroweakParams<f64> = ElectroweakParams::standard_model();

    let result = params.neutrino_electron_cross_section(0.0);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_electroweak_ops_sin2_theta_w() {
    let ew = create_electroweak_field();

    // Test ElectroweakOps trait method sin2_theta_w
    let sin2 = ew.sin2_theta_w();
    assert!(
        sin2 > 0.22 && sin2 < 0.24,
        "sin²θ_W from field = {} should be ~0.231",
        sin2
    );
}

#[test]
fn test_electroweak_ops_w_mass() {
    let ew = create_electroweak_field();

    // Test ElectroweakOps trait method w_mass
    let m_w = ew.w_mass();
    assert!(
        m_w > 80.0 && m_w < 81.0,
        "M_W from field = {} should be ~80.4 GeV",
        m_w
    );
}

#[test]
fn test_electroweak_ops_z_mass() {
    let ew = create_electroweak_field();

    // Test ElectroweakOps trait method z_mass
    let m_z = ew.z_mass();
    assert!(
        (m_z - 91.1880).abs() < 0.1,
        "M_Z from field = {} should be ~91.19 GeV",
        m_z
    );
}

/// Every scalar type solves for the W mass to its own accuracy.
fn check_precision_masses<T: RealField + FromPrimitive + Into<f64>>() {
    let params = ElectroweakParams::<T>::standard_model_precision();
    // PDG 2024, Eq. (10.62): M_W = 80.3692 ± 0.0133 GeV.
    let accuracy = 0.0133 + 16.0 * 80.4 * T::epsilon().into();
    let m_w: f64 = params.w_mass_computed().into();
    assert!((m_w - 80.3692).abs() < accuracy, "{m_w}");
    assert!(params.corrections().is_some());
}

#[test]
fn test_precision_masses_in_each_scalar_type() {
    check_precision_masses::<f32>();
    check_precision_masses::<f64>();
    check_precision_masses::<BFloat16>();
    check_precision_masses::<Float106>();
}

#[test]
fn test_z_mass_computed_with_precision() {
    // Precision mode returns the input Z mass (PDG value)
    let params = ElectroweakParams::<f64>::standard_model_precision();

    let m_z = params.z_mass_computed();
    assert!(
        (m_z - 91.1880).abs() < 0.001,
        "M_Z computed = {} should be exactly 91.1880 GeV",
        m_z
    );
}

/// The tree-level width of a neutrino is `G_F M_Z³ / (12 √2 π)`, with the mass computed from the
/// tree-level relation.
#[test]
fn test_z_partial_width_without_corrections() {
    let params: ElectroweakParams<f64> = ElectroweakParams::standard_model();
    let width = params.z_partial_width_fermion(false, 0.5, 0.0);
    let expected = FERMI_CONSTANT * params.z_mass_computed().powi(3)
        / (12.0 * 2.0_f64.sqrt() * core::f64::consts::PI);
    assert!((width / expected - 1.0).abs() < 1e-13, "{width}");
}

#[test]
fn test_yukawa_coupling() {
    let params: ElectroweakParams<f64> = ElectroweakParams::standard_model();

    // Test roundtrip: mass -> yukawa -> mass
    let test_mass = 100.0; // GeV
    let yukawa = params.yukawa_coupling(test_mass);
    let recovered_mass = params.fermion_mass(yukawa);

    assert!(
        (recovered_mass - test_mass).abs() < 1e-10,
        "Roundtrip mass = {} should equal original {}",
        recovered_mass,
        test_mass
    );
}

#[test]
fn test_standard_model_precision_couplings() {
    let params = ElectroweakParams::<f64>::standard_model_precision();

    // g coupling should be in physical range (~0.65)
    let g = params.g_coupling();
    assert!(g > 0.64 && g < 0.68, "g = {} should be ~0.65", g);

    // g' coupling should be smaller (~0.35)
    let g_prime = params.g_prime_coupling();
    assert!(
        g_prime > 0.33 && g_prime < 0.37,
        "g' = {} should be ~0.35",
        g_prime
    );

    // Check relations still hold
    let e = params.em_coupling();
    let sin = params.sin_theta_w();
    assert!((e - g * sin).abs() < 1e-3, "e = g sin θ_W should hold");
}

/// Δr refers the coupling to zero momentum, so the corrected g keeps `g² sin²θ_W = 4π α(0)`.
#[test]
fn test_precision_couplings_keep_the_low_energy_charge() {
    let params = ElectroweakParams::<f64>::standard_model_precision();
    let e = (4.0 * core::f64::consts::PI * ALPHA_EM).sqrt();
    assert!((params.em_coupling() / e - 1.0).abs() < 1e-4);
    assert!((params.g_prime_coupling() * params.cos_theta_w() / e - 1.0).abs() < 1e-4);
}

/// The minimum lies at a positive |φ|, which a vanishing or negative v cannot be.
#[test]
fn test_symmetry_breaking_is_not_verified_without_a_positive_vev() {
    for vev in [0.0, -246.0, f64::NAN] {
        assert!(!ElectroweakParams::new(0.23, vev, 0.65, 0.35).symmetry_breaking_verified());
    }
}

/// PDG 2024, Table 10.6: `Γ(Z → e⁺e⁻) = 83.955 MeV` and `Γ_Z = 2494.0 MeV` in the Standard Model. The
/// formula leaves out the vertex corrections and gives the total 0.7 % too large.
#[test]
fn test_z_widths_match_the_published_standard_model_values() {
    let params = ElectroweakParams::<f64>::standard_model_precision();
    let electron = params.z_partial_width_fermion(false, -0.5, -1.0);
    assert!((electron / 0.083955 - 1.0).abs() < 5e-3, "{electron}");
    let total = params.z_total_width_computed();
    assert!((total / 2.4940 - 1.0).abs() < 1e-2, "{total}");
}

/// ALEPH, DELPHI, L3, OPAL, SLD, Phys. Rept. 427, 257 (2006), hep-ex/0509008: the combined LEP pole
/// cross section is `σ⁰_had = 41.540 ± 0.037 nb`.
#[test]
fn test_z_pole_cross_section_matches_the_lep_value() {
    let params = ElectroweakParams::<f64>::standard_model_precision();
    let sigma = params.z_resonance_cross_section(91.1880, 2.5).unwrap();
    assert!((sigma / 41.540 - 1.0).abs() < 5e-3, "{sigma}");
}

/// In `f32` the denominator overflows although `s` does not.
#[test]
fn test_z_resonance_cross_section_refuses_an_overflowing_denominator() {
    let params = ElectroweakParams::<f32>::standard_model_precision();
    let error = params.z_resonance_cross_section(1e10, 2.5).unwrap_err();
    assert!(matches!(error.0, PhysicsErrorEnum::NumericalInstability(_)));
}
