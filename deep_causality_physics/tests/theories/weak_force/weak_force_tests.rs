/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Comprehensive tests for Weak Force — SU(2)_L gauge theory.
//!
//! Coverage includes:
//! - Physical constants (G_F, M_W, M_Z, θ_W)
//! - Propagators (charged and neutral current)
//! - Decay widths and lifetimes
//! - Weak isospin representations
//! - SU(2) generators (Pauli matrices)

use deep_causality_algebra::RealField;
use deep_causality_num::{BFloat16, FromPrimitive, lift};
use deep_causality_physics::theories::{
    WeakField, WeakFieldOps, WeakIsospin, pauli_matrices, su2_generators,
};
use deep_causality_physics::{
    FERMI_CONSTANT, HIGGS_VEV, PhysicsErrorEnum, SIN2_THETA_W, W_MASS, Z_MASS,
};
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    BaseTopology, LatticeComplex, Manifold, Simplex, SimplicialComplexBuilder,
};

// ============================================================================
// Test Helpers
// ============================================================================

fn create_weak_field() -> WeakField<f64> {
    let mut builder = SimplicialComplexBuilder::new(0);
    let _ = builder.add_simplex(Simplex::new(vec![0]));
    let complex = builder.build().expect("Failed to build complex");
    let data = CausalTensor::new(vec![0.0], vec![1]).unwrap();
    let base = Manifold::new(complex, data, 0).expect("Failed to create manifold");

    // SU(2): spacetime_dim=4, lie_algebra_dim=3
    let num_points = base.len();
    // Connection shape: [num_points, spacetime_dim, lie_dim]
    let conn = CausalTensor::zeros(&[num_points, 4, 3]);

    // Use constructor from WeakOps specifically for convention compliance
    WeakField::new_field(base, conn).expect("Failed to create WeakField")
}

// ============================================================================
// Physical Constants Tests
// ============================================================================

#[test]
fn test_fermi_constant() {
    // G_F ≈ 1.166 × 10⁻⁵ GeV⁻²
    assert!(
        (FERMI_CONSTANT - 1.1663788e-5).abs() < 1e-14,
        "Fermi constant should match PDG value"
    );
}

#[test]
fn test_w_boson_mass() {
    // M_W ≈ 80.4 GeV
    const {
        assert!(W_MASS > 80.0 && W_MASS < 81.0, "W mass should be ~80.4 GeV");
    }

    let weak = create_weak_field();
    assert_eq!(weak.w_mass(), W_MASS);
}

#[test]
fn test_z_boson_mass() {
    // M_Z ≈ 91.2 GeV
    const {
        assert!(Z_MASS > 91.0 && Z_MASS < 92.0, "Z mass should be ~91.2 GeV");
    }

    let weak = create_weak_field();
    assert_eq!(weak.z_mass(), Z_MASS);
}

#[test]
fn test_weinberg_angle() {
    // sin²θ_W ≈ 0.231
    const {
        assert!(
            SIN2_THETA_W > 0.23 && SIN2_THETA_W < 0.24,
            "sin²θ_W should be ~0.231"
        );
    }

    // Verify relationship: sin²θ_W ≈ 1 - (M_W/M_Z)²
    let computed = 1.0 - (W_MASS / Z_MASS).powi(2);
    assert!(
        (SIN2_THETA_W - computed).abs() < 0.01,
        "sin²θ_W should satisfy 1 - (M_W/M_Z)²"
    );
}

#[test]
fn test_higgs_vev() {
    // v ≈ 246 GeV
    const {
        assert!(
            HIGGS_VEV > 245.0 && HIGGS_VEV < 247.0,
            "Higgs VEV should be ~246 GeV"
        );
    }

    // Verify relationship: v = (√2 G_F)^(-1/2)
    let computed = 1.0 / (2.0_f64.sqrt() * FERMI_CONSTANT).sqrt();
    assert!(
        (HIGGS_VEV - computed).abs() < 1.0,
        "Higgs VEV should satisfy v = (√2 G_F)^(-1/2)"
    );
}

// ============================================================================
// Propagator Tests
// ============================================================================

/// `1/(q² - M_W²)` on both sides of the pole. At rest it is the contact interaction, `-1/M_W²`.
#[test]
fn test_charged_current_propagator_is_a_pole_at_the_w_mass() {
    let at_rest = WeakField::<f64>::charged_current_propagator(0.0).unwrap();
    assert!((at_rest * W_MASS * W_MASS + 1.0).abs() < 1e-14);
    for distance in [-1e4, -1.0, 1e-3, 1e6] {
        let q2 = W_MASS * W_MASS + distance;
        let propagator = WeakField::<f64>::charged_current_propagator(q2).unwrap();
        assert!((propagator * distance - 1.0).abs() < 1e-8, "{distance}");
    }
}

/// The square of the mass is on the pole in every scalar type, whichever way it was rounded.
fn check_poles<T>()
where
    T: RealField + FromPrimitive + Into<f64> + Default + std::fmt::Debug,
{
    let up = WeakIsospin::up_quark();
    let square = |mass: f64| [lift::<T>(mass * mass), lift::<T>(mass) * lift::<T>(mass)];
    for q2 in square(W_MASS) {
        let error = WeakField::<T>::charged_current_propagator(q2).unwrap_err();
        assert!(matches!(error.0, PhysicsErrorEnum::NumericalInstability(_)));
    }
    for q2 in square(Z_MASS) {
        let error = WeakField::<T>::neutral_current_propagator(q2, &up).unwrap_err();
        assert!(matches!(error.0, PhysicsErrorEnum::NumericalInstability(_)));
    }
    assert!(WeakField::<T>::charged_current_propagator(lift::<T>(5e3)).is_ok());
    assert!(WeakField::<T>::neutral_current_propagator(lift::<T>(5e3), &up).is_ok());
}

#[test]
fn test_propagators_refuse_the_pole_f32() {
    check_poles::<f32>();
}

#[test]
fn test_propagators_refuse_the_pole_f64() {
    check_poles::<f64>();
}

#[test]
fn test_propagators_refuse_the_pole_bfloat16() {
    check_poles::<BFloat16>();
}

#[test]
fn test_charged_current_propagator_invalid() {
    let result = WeakField::<f64>::charged_current_propagator(f64::NAN);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

/// The residue at the pole is `g_V² + g_A²`: 1/2 for the neutrino, and for the electron
/// `(-1/2 + 2 sin²θ_W)² + 1/4`.
#[test]
fn test_neutral_current_propagator_residue() {
    let electron = (2.0 * SIN2_THETA_W - 0.5).powi(2) + 0.25;
    for (fermion, residue) in [
        (WeakIsospin::neutrino(), 0.5),
        (WeakIsospin::lepton_doublet(), electron),
    ] {
        for distance in [-1e4, 1.0, 1e6] {
            let q2 = Z_MASS * Z_MASS + distance;
            let propagator = WeakField::<f64>::neutral_current_propagator(q2, &fermion).unwrap();
            assert!((propagator * distance / residue - 1.0).abs() < 1e-11);
        }
    }
}

// ============================================================================
// Decay Width and Lifetime Tests
// ============================================================================

/// Sargent's rule for the tau: the electron channel has 17.8 % of the total width, whose inverse is
/// the lifetime of 290.3 fs, and the muon and electron differ from the tau in the mass alone.
#[test]
fn test_weak_decay_width_of_the_tau() {
    let width = WeakField::<f64>::weak_decay_width(1.77693).unwrap();
    let lifetime = 0.1782 * 6.582119569e-25 / width;
    assert!((lifetime / 290.3e-15 - 1.0).abs() < 0.01, "{lifetime:e}");
}

#[test]
fn test_weak_decay_width_invalid_mass() {
    let result = WeakField::<f64>::weak_decay_width(-1.0);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );

    let result = WeakField::<f64>::weak_decay_width(0.0);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

/// The measured lifetime is 2.19698 µs. The tree-level width leaves out the electron mass and the
/// radiative corrections, which lengthen it by 0.44 %.
#[test]
fn test_muon_lifetime() {
    let lifetime = WeakField::<f64>::muon_lifetime();
    assert!(
        (lifetime * 1.0044 / 2.19698e-6 - 1.0).abs() < 1e-3,
        "{lifetime:e}"
    );
}

/// Nine channels, three leptonic and two hadronic with three colours. The measured width is
/// 2.085 ± 0.042 GeV.
#[test]
fn test_w_boson_width() {
    let width = WeakField::<f64>::w_boson_width();
    assert!((width - 2.085).abs() < 0.042, "{width}");
}

/// The tree-level partial widths are 165.9 MeV for a neutrino, 83.4 MeV for a charged lepton and,
/// with three colours, 285.4 MeV for an up and 367.9 MeV for a down quark. The measured
/// 2495.5 MeV includes the QCD correction to the quarks of about 4 %.
#[test]
fn test_z_boson_width() {
    let width = WeakField::<f64>::z_boson_width();
    let expected = 3.0 * 0.1659 + 3.0 * 0.0834 + 2.0 * 0.2854 + 3.0 * 0.3679;
    assert!(
        (width - expected).abs() < 1e-3,
        "{width} against {expected}"
    );
}

// ============================================================================
// Weak Isospin Tests
// ============================================================================

#[test]
fn test_lepton_doublet() {
    let lepton = WeakIsospin::lepton_doublet();
    assert_eq!(lepton.isospin, 0.5);
    assert_eq!(lepton.i3, -0.5);
    assert_eq!(lepton.hypercharge, -1.0);

    // Electric charge Q = I₃ + Y/2 = -0.5 + (-1)/2 = -1 (electron)
    let q = lepton.electric_charge();
    assert!((q - (-1.0)).abs() < 1e-10, "Electron charge should be -1");
}

#[test]
fn test_neutrino() {
    let nu = WeakIsospin::neutrino();
    assert_eq!(nu.isospin, 0.5);
    assert_eq!(nu.i3, 0.5);

    // Electric charge Q = I₃ + Y/2 = 0.5 + (-1)/2 = 0
    let q = nu.electric_charge();
    assert!(q.abs() < 1e-10, "Neutrino charge should be 0");
}

#[test]
fn test_up_quark() {
    let up = WeakIsospin::up_quark();
    assert_eq!(up.isospin, 0.5);
    assert_eq!(up.i3, 0.5);

    // Electric charge Q = I₃ + Y/2 = 0.5 + (1/3)/2 = 2/3
    let q = up.electric_charge();
    assert!(
        (q - 2.0 / 3.0).abs() < 1e-10,
        "Up quark charge should be +2/3"
    );
}

#[test]
fn test_down_quark() {
    let down = WeakIsospin::down_quark();
    assert_eq!(down.isospin, 0.5);
    assert_eq!(down.i3, -0.5);

    // Electric charge Q = I₃ + Y/2 = -0.5 + (1/3)/2 = -1/3
    let q = down.electric_charge();
    assert!(
        (q - (-1.0 / 3.0)).abs() < 1e-10,
        "Down quark charge should be -1/3"
    );
}

#[test]
fn test_right_handed_electron() {
    let e_r = WeakIsospin::right_handed(-1.0);
    assert_eq!(e_r.isospin, 0.0);
    assert_eq!(e_r.i3, 0.0);
    assert_eq!(e_r.hypercharge, -2.0);

    // Q = 0 + (-2)/2 = -1
    let q = e_r.electric_charge();
    assert!(
        (q - (-1.0)).abs() < 1e-10,
        "Right-handed e charge should be -1"
    );
}

#[test]
fn test_vector_axial_couplings() {
    let nu = WeakIsospin::neutrino();
    let g_v = nu.vector_coupling();
    let g_a = nu.axial_coupling();

    // For neutrino: g_V = I₃, g_A = I₃ = 0.5
    assert!((g_a - 0.5).abs() < 1e-10, "Neutrino g_A should be 0.5");
    // g_V = I₃ - 2Q sin²θ_W = 0.5 - 0 = 0.5
    assert!((g_v - 0.5).abs() < 1e-10, "Neutrino g_V should be 0.5");
}

#[test]
fn test_weak_isospin_refuses_states_outside_a_multiplet() {
    for (isospin, i3) in [
        (0.5, 1.0),
        (0.5, -1.0),
        (0.5, 0.0),
        (1.0, 0.5),
        (0.3, 0.3),
        (-0.5, 0.0),
    ] {
        let error = WeakIsospin::new(isospin, i3, 0.0).unwrap_err();
        assert!(
            matches!(error.0, PhysicsErrorEnum::DimensionMismatch(_)),
            "I = {isospin}, I3 = {i3}"
        );
    }
}

#[test]
fn test_weak_isospin_refuses_numbers_that_are_not_finite() {
    for bad in [f64::NAN, f64::INFINITY] {
        for result in [
            WeakIsospin::new(bad, 0.5, 0.0),
            WeakIsospin::new(0.5, bad, 0.0),
            WeakIsospin::new(0.5, 0.5, bad),
        ] {
            assert!(matches!(
                result.unwrap_err().0,
                PhysicsErrorEnum::NumericalInstability(_)
            ));
        }
    }
}

/// The states of a triplet, as the W bosons.
#[test]
fn test_weak_isospin_accepts_a_triplet() {
    for i3 in [-1.0, 0.0, 1.0] {
        let state = WeakIsospin::new(1.0, i3, i3).unwrap();
        assert_eq!(state.hypercharge, 0.0);
        assert_eq!(state.electric_charge(), i3);
    }
}

// ============================================================================
// SU(2) Generator Tests
// ============================================================================

type Matrix = [(f64, f64); 4];

/// `a b - b a` for complex 2×2 matrices in row-major order.
fn commutator(a: &Matrix, b: &Matrix) -> Matrix {
    let product = |x: &Matrix, y: &Matrix, i: usize| {
        let (row, col) = (i / 2, i % 2);
        (0..2).fold((0.0, 0.0), |sum, k| {
            let ((xr, xi), (yr, yi)) = (x[row * 2 + k], y[k * 2 + col]);
            (sum.0 + xr * yr - xi * yi, sum.1 + xr * yi + xi * yr)
        })
    };
    core::array::from_fn(|i| {
        let (ab, ba) = (product(a, b, i), product(b, a, i));
        (ab.0 - ba.0, ab.1 - ba.1)
    })
}

/// `[T_a, T_b] = i ε_abc T_c` fixes the generators up to a rotation, and the diagonal `σ₃` with
/// the real `σ₁` removes that.
#[test]
fn test_su2_generators_satisfy_the_lie_algebra() {
    let t = su2_generators();
    for (a, b, c) in [(0, 1, 2), (1, 2, 0), (2, 0, 1)] {
        let i_t_c = t[c].map(|(re, im)| (-im, re));
        assert_eq!(commutator(&t[a], &t[b]), i_t_c);
    }
    let sigma = pauli_matrices();
    assert_eq!(sigma[0], [(0.0, 0.0), (1.0, 0.0), (1.0, 0.0), (0.0, 0.0)]);
    assert_eq!(sigma[2], [(1.0, 0.0), (0.0, 0.0), (0.0, 0.0), (-1.0, 0.0)]);
    for (t_a, sigma_a) in t.iter().zip(&sigma) {
        assert_eq!(t_a.map(|(re, im)| (2.0 * re, 2.0 * im)), *sigma_a);
    }
}

// ============================================================================
// Gauge Field Structure Tests
// ============================================================================

#[test]
fn test_weak_field_is_non_abelian() {
    let weak = create_weak_field();
    assert!(!weak.is_abelian(), "SU(2) should be non-abelian");
}

#[test]
fn test_weak_field_west_coast() {
    let weak = create_weak_field();
    assert!(
        weak.is_west_coast(),
        "Weak field should use West Coast signature"
    );
}

// ============================================================================
// Additional Coverage Tests
// ============================================================================

#[test]
fn test_weak_isospin_new_ok_path() {
    // Valid case: I₃ = 0.5, isospin = 0.5, charge = 2/3 (up quark)
    let result = WeakIsospin::new(0.5, 0.5, 2.0 / 3.0);
    assert!(result.is_ok(), "Valid parameters should succeed");

    let isospin = result.unwrap();
    assert_eq!(isospin.isospin, 0.5);
    assert_eq!(isospin.i3, 0.5);
    // hypercharge = 2 * (charge - i3) = 2 * (2/3 - 0.5) = 2 * 1/6 = 1/3
    assert!(
        (isospin.hypercharge - 1.0 / 3.0).abs() < 1e-10,
        "Hypercharge should be 1/3"
    );
}

#[test]
fn test_weak_isospin_new_boundary_case() {
    // Boundary case: I₃ = I exactly
    let result = WeakIsospin::new(0.5, 0.5, 0.0);
    assert!(result.is_ok(), "|I₃| = I should be valid");

    // Case: I₃ = -I exactly
    let result = WeakIsospin::new(0.5, -0.5, 0.0);
    assert!(result.is_ok(), "I₃ = -I should be valid");
}

/// `g_L = 2 I₃ - 2 Q sin²θ_W` and `g_R = -2 Q sin²θ_W` with `sin²θ_W = 0.23129` (PDG 2024).
#[test]
fn test_weak_isospin_chiral_couplings() {
    let s = 0.23129;
    for (fermion, left, right) in [
        (WeakIsospin::neutrino(), 1.0, 0.0),
        (WeakIsospin::lepton_doublet(), 2.0 * s - 1.0, 2.0 * s),
        (WeakIsospin::up_quark(), 1.0 - 4.0 / 3.0 * s, -4.0 / 3.0 * s),
        (
            WeakIsospin::down_quark(),
            2.0 / 3.0 * s - 1.0,
            2.0 / 3.0 * s,
        ),
        (WeakIsospin::right_handed(-1.0), 2.0 * s, 2.0 * s),
    ] {
        assert!((fermion.left_coupling() - left).abs() < 1e-12);
        assert!((fermion.right_coupling() - right).abs() < 1e-12);
    }
}

#[test]
fn test_weak_isospin_default() {
    let default = WeakIsospin::default();
    let lepton = WeakIsospin::lepton_doublet();

    // Default should be lepton doublet
    assert_eq!(default.isospin, lepton.isospin);
    assert_eq!(default.i3, lepton.i3);
    assert_eq!(default.hypercharge, lepton.hypercharge);
}

#[test]
fn test_weak_field_ops_fermi_constant() {
    let weak = create_weak_field();
    let gf = weak.fermi_constant();

    assert!(
        (gf - FERMI_CONSTANT).abs() < 1e-15,
        "fermi_constant() should return FERMI_CONSTANT"
    );
}

#[test]
fn test_weak_field_ops_sin2_theta_w() {
    let weak = create_weak_field();
    let sin2 = weak.sin2_theta_w();

    assert!(
        (sin2 - SIN2_THETA_W).abs() < 1e-15,
        "sin2_theta_w() should return SIN2_THETA_W"
    );
}

/// A `WeakField` whose SU(2) connection is supplied by the caller.
///
/// `create_weak_field` uses a zero connection, where `F = dA + g[A, A]` vanishes term by term and
/// nothing about either term is observable. The tests below need a connection that is actually
/// there.
fn weak_field_with_connection(conn_data: Vec<f64>) -> WeakField<f64> {
    let mut builder = SimplicialComplexBuilder::new(0);
    let _ = builder.add_simplex(Simplex::new(vec![0]));
    let complex = builder.build().expect("Failed to build complex");
    let data = CausalTensor::new(vec![0.0], vec![1]).unwrap();
    let base = Manifold::new(complex, data, 0).expect("Failed to create manifold");

    let num_points = base.len();
    assert_eq!(conn_data.len(), num_points * 4 * 3, "connection shape");
    let conn = CausalTensor::from_vec(conn_data, &[num_points, 4, 3]);
    WeakField::new_field(base, conn).expect("Failed to create WeakField")
}

/// The grid of a field on a single point.
fn one_point() -> LatticeComplex<4, f64> {
    LatticeComplex::open([1; 4])
}

/// An SU(2) connection with two independent non-zero components.
///
/// Index layout is `[point, mu, a]`, flattened as `mu * 3 + a` for a single point.
/// `A_1^0 = 2` and `A_2^1 = 3`, so the commutator `f^{abc} A_mu^b A_nu^c` has a term to build
/// from and the two entries sit in different spacetime and different Lie slots.
fn su2_connection(scale: f64) -> Vec<f64> {
    let mut conn = vec![0.0f64; 4 * 3];
    conn[3] = 2.0 * scale; // A_1^0 -> mu = 1, a = 0
    conn[7] = 3.0 * scale; // A_2^1 -> mu = 2, a = 1
    conn
}

#[test]
fn test_weak_field_strength_vanishes_for_a_zero_connection() {
    // The flat limit. It pins neither term on its own, so it sits beside the tests below rather
    // than standing in for them.
    let weak = create_weak_field();
    let f = weak.weak_field_strength(&one_point(), &[1.0; 4]).unwrap();

    assert_eq!(f.shape(), &[1, 4, 4, 3]);
    for val in f.as_slice() {
        assert!(val.abs() < 1e-10, "F must vanish when A = 0");
    }
}

#[test]
fn test_weak_field_strength_is_antisymmetric_in_its_spacetime_indices() {
    // F^a_{mu nu} = -F^a_{nu mu} for any connection, and the diagonal vanishes. Both are
    // structural, hold in every convention, and need no oracle.
    let f = weak_field_with_connection(su2_connection(1.0))
        .weak_field_strength(&one_point(), &[1.0; 4])
        .unwrap();
    let d = f.as_slice();
    let idx = |mu: usize, nu: usize, a: usize| mu * (4 * 3) + nu * 3 + a;

    for a in 0..3 {
        for mu in 0..4 {
            assert!(
                d[idx(mu, mu, a)].abs() < 1e-12,
                "F^{a}_{{{mu}{mu}}} = {} must be zero",
                d[idx(mu, mu, a)]
            );
            for nu in 0..4 {
                assert!(
                    (d[idx(mu, nu, a)] + d[idx(nu, mu, a)]).abs() < 1e-12,
                    "antisymmetry broken at a={a}, mu={mu}, nu={nu}"
                );
            }
        }
    }
}

#[test]
fn test_weak_field_strength_is_non_zero_for_a_non_zero_connection() {
    let f = weak_field_with_connection(su2_connection(1.0))
        .weak_field_strength(&one_point(), &[1.0; 4])
        .unwrap();
    assert!(
        f.as_slice().iter().any(|v: &f64| v.abs() > 1e-9),
        "a non-zero SU(2) connection must produce a non-zero field strength"
    );
}

/// A uniform connection has the self-interaction alone: `F_12 = g A_1 × A_2 = 6 g ê_3` with
/// `g = 2 M_W / v`, and every other component vanishes.
#[test]
fn test_weak_field_strength_of_a_uniform_connection() {
    let f = weak_field_with_connection(su2_connection(1.0))
        .weak_field_strength(&one_point(), &[1.0; 4])
        .unwrap();
    let want = 6.0 * 2.0 * W_MASS / HIGGS_VEV;
    for (i, value) in f.as_slice().iter().enumerate() {
        let want = match i {
            20 => want,  // F_12^2 at (1 * 4 + 2) * 3 + 2
            29 => -want, // F_21^2 at (2 * 4 + 1) * 3 + 2
            _ => 0.0,
        };
        assert!((value - want).abs() < 1e-12, "entry {i}: {value}, {want}");
    }
}

#[test]
fn test_weak_field_strength_rejects_a_grid_of_another_size() {
    let error = create_weak_field()
        .weak_field_strength(&LatticeComplex::open([1, 1, 2, 1]), &[1.0; 4])
        .unwrap_err();
    assert!(matches!(error.0, PhysicsErrorEnum::TopologyError(_)));
}

#[test]
fn test_weak_field_strength_is_not_linear_in_the_connection() {
    // This is the test for the non-abelian term, and it needs no convention.
    //
    // `F = dA + g[A, A]` splits into a part linear in A and a part quadratic in A, so
    // `F(kA) = k dA + k^2 g[A, A]` and
    //
    //   F(2A) - 2 F(A) = (4 - 2) g[A, A] = 2 g[A, A]
    //
    // A U(1)-style field strength, or one that dropped the commutator, is exactly linear in A and
    // leaves this difference at zero. A non-zero difference is the commutator, isolated.
    let f1 = weak_field_with_connection(su2_connection(1.0))
        .weak_field_strength(&one_point(), &[1.0; 4])
        .unwrap();
    let f2 = weak_field_with_connection(su2_connection(2.0))
        .weak_field_strength(&one_point(), &[1.0; 4])
        .unwrap();

    let commutator: Vec<f64> = f2
        .as_slice()
        .iter()
        .zip(f1.as_slice())
        .map(|(a, b)| a - 2.0 * b)
        .collect();

    let largest = commutator.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
    assert!(
        largest > 1e-9,
        "F is linear in A, so the commutator term g[A, A] is absent or zero; \
         largest |F(2A) - 2F(A)| = {largest:e}"
    );
}

#[test]
fn test_neutral_current_propagator_nan_error() {
    let nu = WeakIsospin::neutrino();
    let result = WeakField::<f64>::neutral_current_propagator(f64::NAN, &nu);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

#[test]
fn test_neutral_current_propagator_infinity_error() {
    let nu = WeakIsospin::neutrino();
    let result = WeakField::<f64>::neutral_current_propagator(f64::INFINITY, &nu);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ),
        "expected a NumericalInstability refusal"
    );
}

#[test]
fn test_weak_decay_width_nan_error() {
    let result = WeakField::<f64>::weak_decay_width(f64::NAN);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_weak_decay_width_infinity_error() {
    let result = WeakField::<f64>::weak_decay_width(f64::INFINITY);
    assert!(
        matches!(
            result.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_right_handed_up_quark() {
    // Right-handed up quark: I=0, I₃=0, Q=+2/3
    let u_r = WeakIsospin::right_handed(2.0 / 3.0);
    assert_eq!(u_r.isospin, 0.0);
    assert_eq!(u_r.i3, 0.0);
    // Y = 2Q = 4/3
    assert!((u_r.hypercharge - 4.0 / 3.0).abs() < 1e-10);

    // Electric charge: Q = I₃ + Y/2 = 0 + (4/3)/2 = 2/3
    let q = u_r.electric_charge();
    assert!(
        (q - 2.0 / 3.0).abs() < 1e-10,
        "Right-handed u charge should be +2/3"
    );
}

#[test]
fn test_weak_isospin_edge_case_singlet() {
    // I = 0 singlet
    let singlet = WeakIsospin::new(0.0, 0.0, 0.0);
    assert!(singlet.is_ok(), "Singlet should be valid");

    let s = singlet.unwrap();
    assert_eq!(s.isospin, 0.0);
    assert_eq!(s.i3, 0.0);
    // Y = 2*(Q - I₃) = 0
    assert_eq!(s.hypercharge, 0.0);
}

#[test]
fn test_weak_isospin_refuses_a_negative_isospin_within_rounding_of_zero() {
    let error = WeakIsospin::new(-1e-11, 0.0, 0.0).unwrap_err();
    assert!(matches!(error.0, PhysicsErrorEnum::DimensionMismatch(_)));
}

#[test]
fn test_weak_isospin_refuses_a_hypercharge_that_overflows() {
    for charge in [f64::MAX, -f64::MAX] {
        let error = WeakIsospin::new(0.5, 0.5, charge).unwrap_err();
        assert!(matches!(error.0, PhysicsErrorEnum::NumericalInstability(_)));
    }
}

#[test]
fn test_weak_observables_refuse_a_non_finite_result() {
    let bad = WeakIsospin {
        isospin: 0.5,
        i3: 0.5,
        hypercharge: f64::NAN,
    };
    let coupling = WeakField::<f64>::neutral_current_propagator(1.0, &bad);
    // The coupling 1e306 is finite. Close to the pole, dividing it by q² - M_Z² overflows.
    let large = WeakIsospin {
        isospin: 0.5,
        i3: 1e153,
        hypercharge: 0.0,
    };
    let near_pole = Z_MASS * Z_MASS + 1e-4;
    let propagator = WeakField::<f64>::neutral_current_propagator(near_pole, &large);
    assert!(WeakField::<f64>::neutral_current_propagator(1.0, &large).is_ok());
    // The fifth power of the mass overflows.
    let width = WeakField::<f64>::weak_decay_width(1e70);
    for result in [coupling, propagator, width] {
        assert!(matches!(
            result.unwrap_err().0,
            PhysicsErrorEnum::NumericalInstability(_)
        ));
    }
}
