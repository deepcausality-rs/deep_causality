/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for the U(1) gauge field of electromagnetism.

use deep_causality_algebra::RealField;
use deep_causality_metric::{EastCoastMetric, LorentzianMetric, Metric, WestCoastMetric};
use deep_causality_multivector::CausalMultiVector;
use deep_causality_num::{BFloat16, FromPrimitive, lift};
use deep_causality_physics::{EM, GaugeEmOps, PhysicsError, PhysicsErrorEnum};
use deep_causality_tensor::{CausalTensor, Tensor};
use deep_causality_topology::{
    GaugeField, Manifold, Simplex, SimplicialComplexBuilder, SimplicialManifold,
};

/// Fields without a symmetry: `E² = 14`, `B² = 195`, `E·B = 52` and `E×B = (1, 4, -3)`.
const E: [f64; 3] = [1.0, 2.0, 3.0];
const B: [f64; 3] = [5.0, 7.0, 11.0];

fn field(e: [f64; 3], b: [f64; 3]) -> EM<f64> {
    EM::from_components(e[0], e[1], e[2], b[0], b[1], b[2]).unwrap()
}

/// A base of separate vertices.
fn vertices(points: usize) -> SimplicialManifold<f64, f64> {
    let mut builder = SimplicialComplexBuilder::new(0);
    for vertex in 0..points {
        builder.add_simplex(Simplex::new(vec![vertex])).unwrap();
    }
    Manifold::new(builder.build().unwrap(), CausalTensor::zeros(&[points]), 0).unwrap()
}

/// The x, y and z components are stored at the data indices 2, 3 and 4.
fn vector(metric: Metric, [x, y, z]: [f64; 3]) -> CausalMultiVector<f64> {
    let mut data = vec![0.0; 1 << metric.dimension()];
    [data[2], data[3], data[4]] = [x, y, z];
    CausalMultiVector::new(data, metric).unwrap()
}

fn west() -> Metric {
    WestCoastMetric::minkowski_4d().into_metric()
}

fn is_dimension_mismatch(error: &PhysicsError) -> bool {
    matches!(error.0, PhysicsErrorEnum::DimensionMismatch(_))
}

fn is_numerical_instability(error: &PhysicsError) -> bool {
    matches!(error.0, PhysicsErrorEnum::NumericalInstability(_))
}

// ============================================================================
// Construction
// ============================================================================

#[test]
fn test_from_components_is_an_abelian_west_coast_field() {
    let field = field(E, B);
    assert!(field.is_west_coast());
    assert!(field.is_abelian());
}

/// A field strength given as a tensor in the (+---) convention `F_ij = -ε_ijk B_k` yields its own
/// electric and magnetic fields, and the same tensor as the constructor from components.
#[test]
fn test_fields_of_a_given_field_strength_tensor() {
    let ([ex, ey, ez], [bx, by, bz]) = ([1.0, 2.0, 3.0], [5.0, 7.0, 11.0]);
    #[rustfmt::skip]
    let f = vec![
        0.0,  ex,  ey,  ez,
        -ex, 0.0, -bz,  by,
        -ey,  bz, 0.0, -bx,
        -ez, -by,  bx, 0.0,
    ];

    let field: EM<f64> = GaugeField::new(
        vertices(1),
        WestCoastMetric::minkowski_4d().into_metric(),
        CausalTensor::zeros(&[1, 4, 1]),
        CausalTensor::from_vec(f.clone(), &[1, 4, 4, 1]),
    )
    .unwrap();

    assert_eq!(field.electric_field().unwrap().data()[2..5], [ex, ey, ez]);
    assert_eq!(field.magnetic_field().unwrap().data()[2..5], [bx, by, bz]);
    // S = E × B.
    assert_eq!(
        field.poynting_vector().unwrap().data()[2..5],
        [1.0, 4.0, -3.0]
    );

    let built = EM::from_components(ex, ey, ez, bx, by, bz).unwrap();
    assert_eq!(built.computed_field_strength().unwrap().as_slice(), f);
}

#[test]
fn test_from_fields_holds_the_fields_at_every_point() {
    let points = 3;
    let field = EM::from_fields(vertices(points), vector(west(), E), vector(west(), B)).unwrap();
    assert_eq!(field.electric_field().unwrap().data()[2..5], E);
    assert_eq!(field.magnetic_field().unwrap().data()[2..5], B);

    let f = field.computed_field_strength().unwrap();
    assert_eq!(f.shape(), &[points, 4, 4, 1]);
    // F_0i = E_i and F_ij = -ε_ijk B_k.
    #[rustfmt::skip]
    let expected = [
         0.0,  1.0,   2.0,  3.0,
        -1.0,  0.0, -11.0,  7.0,
        -2.0, 11.0,   0.0, -5.0,
        -3.0, -7.0,   5.0,  0.0,
    ];
    for point in f.as_slice().chunks(16) {
        assert_eq!(point, expected);
    }
}

#[test]
fn test_from_fields_refuses_two_metrics() {
    let east = EastCoastMetric::minkowski_4d().into_metric();
    let error = EM::from_fields(vertices(1), vector(west(), E), vector(east, B)).unwrap_err();
    assert!(is_dimension_mismatch(&error), "{error:?}");
}

#[test]
fn test_from_fields_refuses_a_space_of_three_dimensions() {
    let space = Metric::Euclidean(3);
    let error = EM::from_fields(vertices(1), vector(space, E), vector(space, B)).unwrap_err();
    assert!(is_dimension_mismatch(&error), "{error:?}");
}

#[test]
fn test_constructors_refuse_components_that_are_not_finite() {
    for bad in [f64::NAN, f64::INFINITY] {
        for i in 0..6 {
            let mut c = [1.0; 6];
            c[i] = bad;
            let error = EM::from_components(c[0], c[1], c[2], c[3], c[4], c[5]).unwrap_err();
            assert!(is_numerical_instability(&error), "{error:?}");
            let (e, b) = ([c[0], c[1], c[2]], [c[3], c[4], c[5]]);
            let error =
                EM::from_fields(vertices(1), vector(west(), e), vector(west(), b)).unwrap_err();
            assert!(is_numerical_instability(&error), "{error:?}");
        }
    }
}

/// A wave has `|E| = |B|`, `E ⟂ B` and carries its energy with the speed of light:
/// `|S| = u`.
#[test]
fn test_plane_wave() {
    for (polarization, e, b) in [
        (0, [3.0, 0.0, 0.0], [0.0, 3.0, 0.0]),
        (1, [0.0, 3.0, 0.0], [0.0, 0.0, 3.0]),
    ] {
        let wave = EM::<f64>::plane_wave(3.0, polarization).unwrap();
        assert_eq!(wave.electric_field().unwrap().data()[2..5], e);
        assert_eq!(wave.magnetic_field().unwrap().data()[2..5], b);
        assert!(wave.is_radiation_field().unwrap());
        assert!(wave.is_null_field().unwrap());
        assert_eq!(wave.energy_density().unwrap(), 9.0);
        assert_eq!(wave.intensity().unwrap(), 9.0);
    }
}

#[test]
fn test_plane_wave_refuses_an_amplitude_that_is_not_finite() {
    for amplitude in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let error = EM::plane_wave(amplitude, 0).unwrap_err();
        assert!(is_numerical_instability(&error), "{error:?}");
    }
}

#[test]
fn test_plane_wave_refuses_a_third_polarization() {
    let error = EM::plane_wave(1.0, 2).unwrap_err();
    assert!(is_dimension_mismatch(&error), "{error:?}");
}

// ============================================================================
// Invariants, energy and momentum
// ============================================================================

#[test]
fn test_invariants_and_densities() {
    let field = field(E, B);
    assert_eq!(field.field_invariant().unwrap(), 362.0); // 2(B² - E²)
    assert_eq!(field.dual_invariant().unwrap(), -208.0); // -4 E·B
    assert_eq!(field.energy_density().unwrap(), 104.5); // (E² + B²)/2
    assert_eq!(field.lagrangian_density().unwrap(), -90.5); // (E² - B²)/2
    assert_eq!(field.intensity().unwrap(), 26.0_f64.sqrt()); // |E×B|
    let momentum = field.momentum_density().unwrap();
    assert_eq!(momentum.data()[2..5], [1.0, 4.0, -3.0]);
}

/// A boost along x with `v = 0.6` and `γ = 1.25` mixes E and B and changes the energy. Both
/// invariants stay, and with them `u² - S² = (E² - B²)²/4 + (E·B)²`.
#[test]
fn test_invariants_do_not_change_under_a_boost() {
    let (v, gamma) = (0.6, 1.25);
    let boosted = field(
        [E[0], gamma * (E[1] - v * B[2]), gamma * (E[2] + v * B[1])],
        [B[0], gamma * (B[1] + v * E[2]), gamma * (B[2] - v * E[1])],
    );
    assert!((boosted.field_invariant().unwrap() - 362.0).abs() < 1e-11);
    assert!((boosted.dual_invariant().unwrap() + 208.0).abs() < 1e-11);

    let energy = boosted.energy_density().unwrap();
    assert!((energy - 104.5).abs() > 1.0, "{energy}");
    let rest = energy.powi(2) - boosted.intensity().unwrap().powi(2);
    assert!((rest - 10894.25).abs() < 1e-9, "{rest}");
}

/// `J × B` for `J = (1, -2, 1/2)`. A magnetic force does no work.
#[test]
fn test_lorentz_force_on_a_current() {
    let force = field(E, B)
        .lorentz_force(&vector(west(), [1.0, -2.0, 0.5]))
        .unwrap();
    assert_eq!(force.data()[2..5], [-25.5, -8.5, 17.0]);
}

#[test]
fn test_lorentz_force_refuses_a_current_of_another_metric() {
    let east = EastCoastMetric::minkowski_4d().into_metric();
    let error = field(E, B).lorentz_force(&vector(east, E)).unwrap_err();
    assert!(is_dimension_mismatch(&error), "{error:?}");
}

// ============================================================================
// Classification
// ============================================================================

/// The class of a field does not depend on its strength.
#[test]
fn test_classification_at_every_field_strength() {
    for scale in [1e-6, 1.0, 1e6] {
        let scaled = |e: [f64; 3], b: [f64; 3]| field(e.map(|x| scale * x), b.map(|x| scale * x));

        let parallel = scaled([1.0, 0.0, 0.0], [1.0, 0.0, 0.0]);
        assert!(!parallel.is_radiation_field().unwrap(), "scale {scale}");
        assert!(parallel.is_null_field().unwrap(), "scale {scale}");

        let crossed = scaled([2.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        assert!(crossed.is_radiation_field().unwrap(), "scale {scale}");
        assert!(!crossed.is_null_field().unwrap(), "scale {scale}");
    }
}

/// With one of the fields absent `E·B = 0`, so the field counts as orthogonal.
#[test]
fn test_classification_of_a_single_field() {
    for field in [field(E, [0.0; 3]), field([0.0; 3], B)] {
        assert!(field.is_radiation_field().unwrap());
        assert!(!field.is_null_field().unwrap());
    }
}

#[test]
fn test_zero_field_is_radiation_and_null() {
    let zero = field([0.0; 3], [0.0; 3]);
    assert!(zero.is_radiation_field().unwrap());
    assert!(zero.is_null_field().unwrap());
    assert_eq!(zero.energy_density().unwrap(), 0.0);
}

/// A wave in an oblique direction is a wave to rounding, and one with a magnetic field along the wave is not.
fn check_oblique_wave<T>()
where
    T: RealField + FromPrimitive + Into<f64> + Default,
{
    // Two rows of a rotation matrix.
    let (e, b) = ([0.36, 0.48, -0.8], [-0.8, 0.6, 0.0]);
    let build = |e: [f64; 3], b: [f64; 3]| {
        let [ex, ey, ez] = e.map(|x| lift::<T>(1e-3 * x));
        let [bx, by, bz] = b.map(|x| lift::<T>(1e-3 * x));
        EM::from_components(ex, ey, ez, bx, by, bz).unwrap()
    };
    let wave = build(e, b);
    assert!(wave.is_radiation_field().unwrap());
    assert!(wave.is_null_field().unwrap());

    let other = build(e, [-0.8, 0.6, 1.5]);
    assert!(!other.is_radiation_field().unwrap());
    assert!(!other.is_null_field().unwrap());
}

#[test]
fn test_oblique_wave_f32() {
    check_oblique_wave::<f32>();
}

#[test]
fn test_oblique_wave_bfloat16() {
    check_oblique_wave::<BFloat16>();
}

#[test]
fn test_classification_refuses_invariants_that_overflow() {
    // E·B = 0 is finite here, and the length of E is not.
    let crossed = field([1e200, 0.0, 0.0], [0.0, 1.0, 0.0]);
    assert!(is_numerical_instability(
        &crossed.is_radiation_field().unwrap_err()
    ));
    let field = field([1e200, 0.0, 0.0], [1e200, 0.0, 0.0]);
    for result in [field.is_radiation_field(), field.is_null_field()] {
        let error = result.unwrap_err();
        assert!(is_numerical_instability(&error), "{error:?}");
    }
}

#[test]
fn test_fields_of_a_permuted_field_strength_are_read_in_logical_order() {
    // F_νμ stored with its axes exchanged is F_μν again.
    let direct = field(E, B);
    let mut transposed = vec![0.0; 16];
    let f = direct.field_strength().as_slice().to_vec();
    for mu in 0..4 {
        for nu in 0..4 {
            transposed[nu * 4 + mu] = f[mu * 4 + nu];
        }
    }
    let strength = CausalTensor::from_vec(transposed, &[1, 4, 4, 1])
        .permute_axes(&[0, 2, 1, 3])
        .unwrap();
    let permuted: EM<f64> = GaugeField::new(
        vertices(1),
        west(),
        CausalTensor::zeros(&[1, 4, 1]),
        strength,
    )
    .unwrap();
    assert_eq!(permuted.electric_field().unwrap(), vector(west(), E));
    assert_eq!(permuted.magnetic_field().unwrap(), vector(west(), B));
}

#[test]
fn test_fields_too_short_for_the_spatial_components_are_refused() {
    // `unchecked` accepts a component count that does not belong to the metric.
    let short = || CausalMultiVector::unchecked(vec![0.0, 0.0, 1.0, 2.0], west());
    for (e, b) in [(short(), vector(west(), B)), (vector(west(), E), short())] {
        let error = EM::from_fields(vertices(1), e, b).map(|_| ()).unwrap_err();
        assert!(is_dimension_mismatch(&error), "{error:?}");
    }
    let error = field(E, B).lorentz_force(&short()).unwrap_err();
    assert!(is_dimension_mismatch(&error), "{error:?}");
}

#[test]
fn test_observables_that_overflow_are_refused() {
    let strong = field([1e200, 0.0, 0.0], [0.0, 2e200, 0.0]);
    let parallel = field([1e200, 0.0, 0.0], [1e200, 0.0, 0.0]);
    for result in [
        strong.energy_density(),
        strong.lagrangian_density(),
        strong.field_invariant(),
        strong.intensity(),
        strong.poynting_vector().map(|_| 0.0),
        parallel.dual_invariant(),
        // E x B = 1e200 is finite, its square is not.
        field([1e200, 0.0, 0.0], [0.0, 1.0, 0.0]).intensity(),
    ] {
        let error = result.unwrap_err();
        assert!(is_numerical_instability(&error), "{error:?}");
    }
}

#[test]
fn test_lorentz_force_refuses_a_non_finite_current() {
    for bad in [f64::NAN, f64::INFINITY] {
        let error = field(E, B)
            .lorentz_force(&vector(west(), [bad, 0.0, 0.0]))
            .unwrap_err();
        assert!(is_numerical_instability(&error), "{error:?}");
    }
}

#[test]
fn test_a_non_finite_field_strength_is_refused() {
    // F_01 = E_x and F_12 = -B_z.
    let with = |index: usize, value: f64| {
        let mut strength = vec![0.0; 16];
        strength[index] = value;
        let strength = CausalTensor::from_vec(strength, &[1, 4, 4, 1]);
        let em: EM<f64> = GaugeField::new(
            vertices(1),
            west(),
            CausalTensor::zeros(&[1, 4, 1]),
            strength,
        )
        .unwrap();
        em
    };
    let error = with(1, f64::NAN).electric_field().unwrap_err();
    assert!(is_numerical_instability(&error), "{error:?}");
    let error = with(6, f64::INFINITY).magnetic_field().unwrap_err();
    assert!(is_numerical_instability(&error), "{error:?}");
}
