/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for gr_ops_impl.rs - GR gauge field operations and trait methods

use deep_causality_algebra::RealField;
use deep_causality_metric::{EastCoastMetric, LorentzianMetric};
use deep_causality_num::FromPrimitive;
use deep_causality_physics::theories::GR;
use deep_causality_physics::theories::general_relativity::{GrOps, lie_index_to_pair};
use deep_causality_physics::{PhysicsError, PhysicsErrorEnum, SPEED_OF_LIGHT};
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    GaugeField, LatticeComplex, Manifold, Simplex, SimplicialComplexBuilder,
};

const MINKOWSKI: [[f64; 4]; 4] = [
    [-1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

/// A field on `points` separate vertices. The connection and the curvature may have any shape with
/// the right number of elements.
fn field_on<S>(points: usize, connection: CausalTensor<S>, riemann: CausalTensor<S>) -> GR<S>
where
    S: RealField + FromPrimitive + Default + std::fmt::Debug,
{
    let mut builder = SimplicialComplexBuilder::new(0);
    for vertex in 0..points {
        builder.add_simplex(Simplex::new(vec![vertex])).unwrap();
    }
    let base = Manifold::new(builder.build().unwrap(), CausalTensor::zeros(&[points]), 0).unwrap();
    let metric = EastCoastMetric::minkowski_4d().into_metric();
    GaugeField::new(base, metric, connection, riemann).unwrap()
}

/// The connection slot `[N, 4, 6]` holding one metric for each point.
fn padded(metrics: &[[[f64; 4]; 4]]) -> CausalTensor<f64> {
    let data = metrics
        .iter()
        .flatten()
        .flat_map(|row| [row[0], row[1], row[2], row[3], 0.0, 0.0])
        .collect();
    CausalTensor::from_vec(data, &[metrics.len(), 4, 6])
}

/// A field without curvature that has the given metric at each point.
fn flat_field(metrics: &[[[f64; 4]; 4]]) -> GR<f64> {
    let points = metrics.len();
    field_on(
        points,
        padded(metrics),
        CausalTensor::zeros(&[points, 4, 4, 6]),
    )
}

/// The exterior Schwarzschild solution in its coordinate basis.
fn schwarzschild_field(mass: f64, r: f64, theta: f64) -> GR<f64> {
    let f = 1.0 - 2.0 * mass / r;
    let tidal = mass / r.powi(3);
    // Orthonormal R_abab for the pairs (t,r), (t,θ), (t,φ), (r,θ), (r,φ), (θ,φ), in
    // the order of the Lorentz generators.
    let pairs = [
        (0, 1, -2.0 * tidal),
        (0, 2, tidal),
        (0, 3, tidal),
        (1, 2, -tidal),
        (1, 3, -tidal),
        (2, 3, 2.0 * tidal),
    ];
    let g = [-f, 1.0 / f, r * r, (r * theta.sin()).powi(2)];
    let mut metric = [[0.0; 4]; 4];
    for (i, &g_ii) in g.iter().enumerate() {
        metric[i][i] = g_ii;
    }
    let mut riemann = vec![0.0; 96];
    for (lie, &(a, b, frame)) in pairs.iter().enumerate() {
        let lowered = frame * (g[a] * g[b]).abs();
        // R^a_bab = g^aa R_abab and R^b_aab = -g^bb R_abab.
        riemann[(a * 4 + b) * 6 + lie] = lowered / g[a];
        riemann[(b * 4 + a) * 6 + lie] = -lowered / g[b];
    }
    field_on(
        1,
        padded(&[metric]),
        CausalTensor::from_vec(riemann, &[1, 4, 4, 6]),
    )
}

/// A field over Minkowski space whose only stored curvature component is `R^ρ_σ` along `lie`.
fn single_component_field(rho: usize, sigma: usize, lie: usize, value: f64) -> GR<f64> {
    let mut riemann = vec![0.0; 96];
    riemann[(rho * 4 + sigma) * 6 + lie] = value;
    field_on(
        1,
        padded(&[MINKOWSKI]),
        CausalTensor::from_vec(riemann, &[1, 4, 4, 6]),
    )
}

fn assert_dimension_mismatch<T: std::fmt::Debug>(result: Result<T, PhysicsError>) {
    let error = result.unwrap_err();
    assert!(
        matches!(error.0, PhysicsErrorEnum::DimensionMismatch(_)),
        "{error:?}"
    );
}

fn assert_numerical_instability<T: std::fmt::Debug>(result: Result<T, PhysicsError>) {
    let error = result.unwrap_err();
    assert!(
        matches!(error.0, PhysicsErrorEnum::NumericalInstability(_)),
        "{error:?}"
    );
}

fn assert_calculation_error<T: std::fmt::Debug>(result: Result<T, PhysicsError>) {
    let error = result.unwrap_err();
    assert!(
        matches!(error.0, PhysicsErrorEnum::CalculationError(_)),
        "{error:?}"
    );
}

// ============================================================================
// Curvature
// ============================================================================

/// The exterior Schwarzschild solution in its coordinate basis has `K = 48 M² / r⁶` at every
/// latitude, although the metric and the Riemann components are far from their flat values.
#[test]
fn test_kretschmann_scalar_of_schwarzschild_in_coordinates() {
    let (mass, r) = (1.0_f64, 10.0_f64);
    let expected = 48.0 * mass * mass / r.powi(6);

    for theta in [0.4_f64, 1.0, core::f64::consts::FRAC_PI_2] {
        let k = schwarzschild_field(mass, r, theta)
            .kretschmann_scalar()
            .unwrap();
        assert!(
            (k / expected - 1.0).abs() < 1e-12,
            "theta {theta}: K = {k:e}, expected {expected:e}"
        );
    }
}

/// A space of constant curvature `k` has `R^ρ_σμν = k (δ^ρ_μ g_σν - δ^ρ_ν g_σμ)`, and so
/// `R_μν = 3k g_μν`, `R = 12k` and `G_μν = -3k g_μν` in every coordinate basis. Neighbouring
/// geodesics accelerate by `D²ξ = k (u (u·ξ) - ξ (u·u))`: apart along a timelike `u` if `k > 0`.
#[test]
fn test_einstein_tensor_and_geodesic_deviation_of_constant_curvature() {
    let k = 0.25_f64;
    let diagonal = [
        [-0.8, 0.0, 0.0, 0.0],
        [0.0, 1.25, 0.0, 0.0],
        [0.0, 0.0, 100.0, 0.0],
        [0.0, 0.0, 0.0, 30.0],
    ];
    let skewed = [
        [-0.5, 1.0, 0.0, 0.25],
        [1.0, 2.0, 0.5, 0.0],
        [0.0, 0.5, 3.0, -1.0],
        [0.25, 0.0, -1.0, 4.0],
    ];
    let pairs = [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)];

    for g in [diagonal, skewed] {
        let mut connection = vec![0.0; 24];
        let mut riemann = vec![0.0; 96];
        for rho in 0..4 {
            connection[rho * 6..rho * 6 + 4].copy_from_slice(&g[rho]);
            for sigma in 0..4 {
                for (lie, &(mu, nu)) in pairs.iter().enumerate() {
                    let mu_term = if rho == mu { g[sigma][nu] } else { 0.0 };
                    let nu_term = if rho == nu { g[sigma][mu] } else { 0.0 };
                    riemann[(rho * 4 + sigma) * 6 + lie] = k * (mu_term - nu_term);
                }
            }
        }

        let gravity = field_on(
            1,
            CausalTensor::from_vec(connection, &[1, 4, 6]),
            CausalTensor::from_vec(riemann, &[1, 4, 4, 6]),
        );

        assert!((gravity.ricci_scalar().unwrap() - 12.0 * k).abs() < 1e-12);
        let einstein = gravity.einstein_tensor().unwrap();
        assert_eq!(einstein.shape(), &[4, 4]);
        for (i, &got) in einstein.as_slice().iter().enumerate() {
            let want = -3.0 * k * g[i / 4][i % 4];
            assert!(
                (got - want).abs() < 1e-11,
                "G_{}{} = {got}, expected {want}",
                i / 4,
                i % 4
            );
        }

        let (u, xi) = ([1.0, 0.25, 0.0, 0.5], [0.0, 1.0, -2.0, 0.5]);
        let dot = |a: &[f64; 4], b: &[f64; 4]| -> f64 {
            (0..16).map(|i| g[i / 4][i % 4] * a[i / 4] * b[i % 4]).sum()
        };
        let deviation = gravity.geodesic_deviation(&u, &xi).unwrap();
        for (i, &got) in deviation.iter().enumerate() {
            let want = k * (u[i] * dot(&u, &xi) - xi[i] * dot(&u, &u));
            assert!(
                (got - want).abs() < 1e-11,
                "component {i}: {got}, expected {want}"
            );
        }
        assert_dimension_mismatch(gravity.geodesic_deviation(&u[..3], &xi));
    }
}

/// The curvature radius of the Schwarzschild solution is `(r⁶ / 48M²)^(1/4)`.
#[test]
fn test_kretschmann_curvature_radius_of_schwarzschild() {
    let gravity = schwarzschild_field(3.0, 10.0, 1.0);
    let expected = (1e6_f64 / 432.0).sqrt().sqrt();
    let radius = gravity.kretschmann_curvature_radius().unwrap();
    assert!((radius / expected - 1.0).abs() < 1e-12, "{radius}");
}

#[test]
fn test_kretschmann_curvature_radius_flat_spacetime() {
    let gravity = flat_field(&[MINKOWSKI]);
    assert_eq!(gravity.kretschmann_scalar().unwrap(), 0.0);
    assert!(
        gravity
            .kretschmann_curvature_radius()
            .unwrap()
            .is_infinite()
    );
}

/// `R^0_1` along (2,3) has one timelike index, so its square enters K with a minus sign: the two
/// orders of the pair give `K = -2 R²`.
#[test]
fn test_kretschmann_curvature_radius_refuses_a_negative_scalar() {
    let gravity = single_component_field(0, 1, 5, 3.0);
    assert!((gravity.kretschmann_scalar().unwrap() + 18.0).abs() < 1e-12);
    assert_calculation_error(gravity.kretschmann_curvature_radius());
}

#[test]
fn test_kretschmann_curvature_radius_refuses_nan() {
    let gravity = single_component_field(1, 2, 5, f64::NAN);
    assert_numerical_instability(gravity.kretschmann_curvature_radius());
}

/// The curvature component is finite and its square is not. An infinite `K` would give the radius 0.
#[test]
fn test_kretschmann_scalar_that_overflows_is_refused() {
    let gravity = single_component_field(1, 2, 5, 1e200);
    assert_numerical_instability(gravity.kretschmann_scalar());
    assert_numerical_instability(gravity.kretschmann_curvature_radius());
}

/// An implementation of [`GrOps`] that states its Kretschmann scalar and nothing else.
struct StatedKretschmann(f64);

impl GrOps<f64> for StatedKretschmann {
    fn kretschmann_scalar(&self) -> Result<f64, PhysicsError> {
        Ok(self.0)
    }
    fn ricci_tensor(&self) -> Result<CausalTensor<f64>, PhysicsError> {
        unimplemented!()
    }
    fn ricci_scalar(&self) -> Result<f64, PhysicsError> {
        unimplemented!()
    }
    fn einstein_tensor(&self) -> Result<CausalTensor<f64>, PhysicsError> {
        unimplemented!()
    }
    fn geodesic_deviation(&self, _: &[f64], _: &[f64]) -> Result<Vec<f64>, PhysicsError> {
        unimplemented!()
    }
    fn proper_time(&self, _: &[Vec<f64>]) -> Result<f64, PhysicsError> {
        unimplemented!()
    }
    fn metric_tensor(&self) -> &CausalTensor<f64> {
        unimplemented!()
    }
    fn compute_riemann_from_christoffel(
        &self,
        _: &LatticeComplex<4, f64>,
        _: &[f64; 4],
    ) -> Result<CausalTensor<f64>, PhysicsError> {
        unimplemented!()
    }
    fn momentum_constraint_field(
        &self,
        _: &CausalTensor<f64>,
        _: Option<&CausalTensor<f64>>,
    ) -> Result<CausalTensor<f64>, PhysicsError> {
        unimplemented!()
    }
}

/// The provided method checks the scalar of any implementation of the trait.
#[test]
fn test_curvature_radius_of_a_stated_scalar() {
    let radius = StatedKretschmann(16.0).kretschmann_curvature_radius();
    assert!((radius.unwrap() - 0.5).abs() < 1e-15);
    for k in [f64::INFINITY, f64::NEG_INFINITY, f64::NAN, -1.0] {
        assert_calculation_error(StatedKretschmann(k).kretschmann_curvature_radius());
    }
}

#[test]
fn test_curvature_operations_refuse_a_field_strength_that_is_not_finite() {
    let (u, xi) = ([1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0]);
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let gravity = single_component_field(0, 0, 0, value);
        assert_numerical_instability(gravity.ricci_tensor());
        assert_numerical_instability(gravity.ricci_scalar());
        assert_numerical_instability(gravity.einstein_tensor());
        assert_numerical_instability(gravity.kretschmann_scalar());
        assert_numerical_instability(gravity.geodesic_deviation(&u, &xi));
        assert_numerical_instability(gravity.geodesic_deviation_si(&u, &xi));
    }
}

/// The inputs are finite and the results are not.
#[test]
fn test_curvature_results_that_overflow_are_refused() {
    // R_01 = R^ρ_0ρ1 is the sum of two components of 1.5e308.
    let mut riemann = vec![0.0; 96];
    riemann[(2 * 4) * 6 + 3] = -1.5e308; // R^2_012 = -R^2_021
    riemann[(3 * 4) * 6 + 4] = -1.5e308; // R^3_013 = -R^3_031
    let riemann = CausalTensor::from_vec(riemann, &[1, 4, 4, 6]);
    let gravity = field_on(1, padded(&[MINKOWSKI]), riemann);
    assert_numerical_instability(gravity.ricci_tensor());

    // R_11 = 1e200 with g^11 = 1e200.
    let mut metric = MINKOWSKI;
    metric[1][1] = 1e-200;
    let mut riemann = vec![0.0; 96];
    riemann[(2 * 4 + 1) * 6 + 3] = -1e200; // R^2_112 = -R^2_121
    let riemann = CausalTensor::from_vec(riemann, &[1, 4, 4, 6]);
    let gravity = field_on(1, padded(&[metric]), riemann);
    assert!(gravity.ricci_tensor().is_ok());
    assert_numerical_instability(gravity.ricci_scalar());

    // R^1_010 = -1e300 gives an acceleration that is finite until it is multiplied by c².
    let gravity = single_component_field(1, 0, 0, 1e300);
    let (u, xi) = ([1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0]);
    assert!(gravity.geodesic_deviation(&u, &xi).is_ok());
    assert_numerical_instability(gravity.geodesic_deviation_si(&u, &xi));
}

/// A space of constant curvature `k`, `R^ρ_σμν = k (δ^ρ_μ g_σν - δ^ρ_ν g_σμ)`, has `R = 12 k`. The
/// axes are spherical at 1 AU, where the determinant 5e44 of the metric overflows `f32`.
#[test]
fn test_ricci_scalar_in_f32_at_the_distance_of_the_sun() {
    let (k, r) = (0.25f32, 1.5e11f32);
    let g = [-1.0, 1.0, r * r, r * r];
    let mut connection = vec![0.0; 24];
    let mut riemann = vec![0.0; 96];
    for (i, &g_ii) in g.iter().enumerate() {
        connection[i * 6 + i] = g_ii;
    }
    for lie in 0..6 {
        let (mu, nu) = lie_index_to_pair(lie).unwrap();
        riemann[(mu * 4 + nu) * 6 + lie] = k * g[nu];
        riemann[(nu * 4 + mu) * 6 + lie] = -k * g[mu];
    }
    let gravity: GR<f32> = field_on(
        1,
        CausalTensor::from_vec(connection, &[1, 4, 6]),
        CausalTensor::from_vec(riemann, &[1, 4, 4, 6]),
    );
    let scalar = gravity.ricci_scalar().unwrap();
    assert!((scalar / (12.0 * k) - 1.0).abs() < 1e-6, "{scalar}");
}

/// The scalars do not depend on the unit of length. In coordinates counted in units of 10⁵ the
/// metric entries are 10⁻¹⁰ of their former size, and the curvature is that of the same space.
#[test]
fn test_kretschmann_scalar_of_a_metric_in_small_units() {
    let mut metric = MINKOWSKI;
    metric.iter_mut().flatten().for_each(|g| *g *= 1e-10);
    assert_eq!(flat_field(&[metric]).kretschmann_scalar().unwrap(), 0.0);
}

#[test]
fn test_curvature_scalars_refuse_a_singular_metric() {
    let mut degenerate = MINKOWSKI;
    degenerate[2] = degenerate[1];
    for metric in [[[0.0; 4]; 4], degenerate] {
        let gravity = flat_field(&[metric]);
        assert_numerical_instability(gravity.kretschmann_scalar());
        assert_numerical_instability(gravity.ricci_scalar());
    }
}

#[test]
fn test_curvature_scalars_refuse_a_metric_that_is_not_finite() {
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut metric = MINKOWSKI;
        metric[1][1] = value;
        let gravity = flat_field(&[metric]);
        assert_numerical_instability(gravity.kretschmann_scalar());
        assert_numerical_instability(gravity.ricci_scalar());
    }
}

/// The constructor checks the number of elements only, so a field may hold a metric in a shape that
/// does not say where its rows are.
#[test]
fn test_curvature_scalars_refuse_a_metric_of_another_shape() {
    for shape in [&[8, 3][..], &[24], &[2, 12]] {
        let gravity = field_on(
            1,
            CausalTensor::from_vec(vec![1.0; 24], shape),
            CausalTensor::zeros(&[1, 4, 4, 6]),
        );
        assert_dimension_mismatch(gravity.ricci_scalar());
        assert_dimension_mismatch(gravity.einstein_tensor());
    }
}

#[test]
fn test_curvature_contractions_refuse_several_points() {
    let gravity = flat_field(&[MINKOWSKI, MINKOWSKI]);
    assert_dimension_mismatch(gravity.ricci_tensor());
    assert_dimension_mismatch(gravity.ricci_scalar());
    assert_dimension_mismatch(gravity.einstein_tensor());
    assert_dimension_mismatch(gravity.kretschmann_scalar());
    assert_dimension_mismatch(gravity.geodesic_deviation(&[1.0, 0.0, 0.0, 0.0], &[0.0; 4]));
}

/// Dust falling from rest above a mass is stretched along the radius by `2M/r³` and squeezed across
/// it by `M/r³`. The SI form multiplies by c².
#[test]
fn test_geodesic_deviation_is_the_newtonian_tide() {
    let (mass, r) = (1.0_f64, 10.0_f64);
    let gravity = schwarzschild_field(mass, r, core::f64::consts::FRAC_PI_2);
    let at_rest = [1.0 / 0.8_f64.sqrt(), 0.0, 0.0, 0.0];
    for (axis, tide) in [(1, 2.0 * mass / r.powi(3)), (2, -mass / r.powi(3))] {
        let mut separation = [0.0; 4];
        separation[axis] = 0.5;
        let geometric = gravity.geodesic_deviation(&at_rest, &separation).unwrap();
        let si = gravity
            .geodesic_deviation_si(&at_rest, &separation)
            .unwrap();
        for i in 0..4 {
            let expected = tide * separation[i];
            assert!((geometric[i] - expected).abs() < 1e-15);
            // c² = 8.987551787368176e16 m²/s²
            assert!((si[i] - 8.987551787368176e16 * expected).abs() < 1e2);
        }
    }
}

// ============================================================================
// Paths and masses
// ============================================================================

/// `τ² = 5² - 3²` in the rest frame. The same interval in coordinates `t = t' + x'/2` needs the
/// off-diagonal metric components.
#[test]
fn test_proper_time_of_a_moving_clock() {
    let mut skewed = MINKOWSKI;
    skewed[0][1] = -0.5;
    skewed[1][0] = -0.5;
    skewed[1][1] = 0.75;
    let origin = vec![0.0; 4];
    for (metric, end) in [
        (MINKOWSKI, vec![5.0, 3.0, 0.0, 0.0]),
        (skewed, vec![3.5, 3.0, 0.0, 0.0]),
    ] {
        let gravity = flat_field(&[metric]);
        let path = [origin.clone(), end];
        let tau = gravity.proper_time(&path).unwrap();
        assert!((tau - 4.0).abs() < 1e-14, "{tau}");
        let seconds = gravity.proper_time_si(&path).unwrap();
        assert!((seconds * SPEED_OF_LIGHT - 4.0).abs() < 1e-14, "{seconds}");
    }
}

#[test]
fn test_proper_time_refuses_several_points() {
    let gravity = flat_field(&[MINKOWSKI, MINKOWSKI]);
    assert_dimension_mismatch(gravity.proper_time(&[vec![0.0; 4], vec![1.0, 0.0, 0.0, 0.0]]));
}

/// The solar mass parameter GM = 1.32712440018e20 m³/s² gives a radius of 2953.25 m. The tolerance
/// covers the uncertainty of G in the mass.
#[test]
fn test_schwarzschild_radius_of_the_sun() {
    let radius = GR::<f64>::schwarzschild_radius(1.98841e30);
    assert!((radius - 2953.25).abs() < 0.1, "{radius}");
}

#[test]
fn test_metric_tensor_is_the_connection_slot() {
    let gravity = flat_field(&[MINKOWSKI]);
    assert_eq!(gravity.metric_tensor(), &padded(&[MINKOWSKI]));
}

#[test]
fn test_gauge_group_name() {
    assert_eq!(flat_field(&[MINKOWSKI]).gauge_group_name(), "SO(3,1)");
}

// ============================================================================
// Spin connection
// ============================================================================

/// A connection on a single point is uniform, so `R_μν = [A_μ, A_ν]` with the Lorentz bracket. A rotation and a
/// boost about different axes give a boost about the third: `[J₁, K₂] = K₃`.
#[test]
fn test_compute_riemann_from_christoffel_uses_the_lorentz_bracket() {
    let mut builder = SimplicialComplexBuilder::new(0);
    builder.add_simplex(Simplex::new(vec![0])).unwrap();
    let complex = builder.build().unwrap();
    let base = Manifold::new(complex, CausalTensor::zeros(&[1]), 0).unwrap();

    let mut connection = vec![0.0; 4 * 6];
    connection[0] = 2.0; // A_0 = 2 J₁
    connection[6 + 4] = 3.0; // A_1 = 3 K₂
    let gr: GR<f64> = GaugeField::new(
        base,
        EastCoastMetric::minkowski_4d().into_metric(),
        CausalTensor::from_vec(connection, &[1, 4, 6]),
        CausalTensor::zeros(&[1, 4, 4, 6]),
    )
    .unwrap();

    let riemann = gr
        .compute_riemann_from_christoffel(&LatticeComplex::open([1; 4]), &[1.0; 4])
        .expect("one point");
    let component = |mu: usize, nu: usize| &riemann.as_slice()[(mu * 4 + nu) * 6..][..6];
    assert_eq!(component(0, 1), [0.0, 0.0, 0.0, 0.0, 0.0, 6.0]);
    assert_eq!(component(1, 0), [0.0, 0.0, 0.0, 0.0, 0.0, -6.0]);
}

/// The unit sphere in the frame `e¹ = dθ`, `e² = sin θ dφ` has the spin connection
/// `ω = -cos θ dφ J₃` up to orientation and the curvature `dω = sin θ dθ∧dφ`, which is one per
/// unit area. Coordinates are `(t, θ, φ, z)` and the differences are of second order.
#[test]
fn test_compute_riemann_from_christoffel_of_the_unit_sphere() {
    let largest_error = |n: usize| {
        let h = 1.0 / (n - 1) as f64;
        let theta = |i: usize| 1.0 + h * i as f64;
        let mut builder = SimplicialComplexBuilder::new(0);
        for vertex in 0..n {
            builder.add_simplex(Simplex::new(vec![vertex])).unwrap();
        }
        let base = Manifold::new(builder.build().unwrap(), CausalTensor::zeros(&[n]), 0).unwrap();
        let mut connection = vec![0.0; n * 4 * 6];
        for i in 0..n {
            connection[(i * 4 + 2) * 6 + 2] = -theta(i).cos(); // ω_φ along J₃
        }
        let gr: GR<f64> = GaugeField::new(
            base,
            EastCoastMetric::minkowski_4d().into_metric(),
            CausalTensor::from_vec(connection, &[n, 4, 6]),
            CausalTensor::zeros(&[n, 4, 4, 6]),
        )
        .unwrap();
        let riemann = gr
            .compute_riemann_from_christoffel(
                &LatticeComplex::open([1, n, 1, 1]),
                &[1.0, h, 1.0, 1.0],
            )
            .unwrap();
        (0..n)
            .map(|i| (riemann.get(&[i, 1, 2, 2]).unwrap() / theta(i).sin() - 1.0).abs())
            .fold(0.0, f64::max)
    };
    let (coarse, fine) = (largest_error(11), largest_error(21));
    assert!(fine < 1e-3, "off by {fine}");
    let order = (coarse / fine).log2();
    assert!((order - 2.0).abs() < 0.2, "order {order}");
}

#[test]
fn test_compute_riemann_from_christoffel_rejects_a_grid_of_another_size() {
    let mut builder = SimplicialComplexBuilder::new(0);
    builder.add_simplex(Simplex::new(vec![0])).unwrap();
    let base = Manifold::new(builder.build().unwrap(), CausalTensor::zeros(&[1]), 0).unwrap();
    let gr: GR<f64> = GaugeField::new(
        base,
        EastCoastMetric::minkowski_4d().into_metric(),
        CausalTensor::zeros(&[1, 4, 6]),
        CausalTensor::zeros(&[1, 4, 4, 6]),
    )
    .unwrap();
    let error = gr
        .compute_riemann_from_christoffel(&LatticeComplex::open([2, 1, 1, 1]), &[1.0; 4])
        .unwrap_err();
    assert!(matches!(error.0, PhysicsErrorEnum::TopologyError(_)));
}

// ============================================================================
// Momentum constraint
// ============================================================================

/// A spatial metric with off-diagonal entries.
fn oblique() -> [[f64; 4]; 4] {
    let mut metric = MINKOWSKI;
    metric[1] = [0.0, 2.0, 0.5, 0.0];
    metric[2] = [0.0, 0.5, 3.0, -1.0];
    metric[3] = [0.0, 0.0, -1.0, 4.0];
    metric
}

/// K_ij of a uniformly shearing slice.
const SHEAR: [f64; 9] = [0.3, 0.1, 0.0, 0.1, -0.2, 0.4, 0.0, 0.4, 0.5];

/// A uniform slice has `D_j T^j_i = 0`, so the constraint is `-8π j_i`, with `8π = 25.1327…`.
#[test]
fn test_momentum_constraint_of_a_uniform_slice() {
    let points = 3;
    let gravity = flat_field(&vec![oblique(); points]);
    let k = CausalTensor::from_vec(SHEAR.repeat(points), &[points, 3, 3]);
    let j: Vec<f64> = (0..3 * points).map(|i| i as f64 - 2.0).collect();
    let matter = CausalTensor::from_vec(j.clone(), &[points, 3]);

    let m = gravity
        .momentum_constraint_field(&k, Some(&matter))
        .unwrap();
    assert_eq!(m.shape(), &[points, 3]);
    for (got, j_i) in m.as_slice().iter().zip(j) {
        let expected = -25.132741228718345 * j_i;
        assert!((got - expected).abs() < 1e-12, "{got} against {expected}");
    }

    let vacuum = gravity.momentum_constraint_field(&k, None).unwrap();
    assert!(vacuum.as_slice().iter().all(|&m_i| m_i == 0.0));
}

#[test]
fn test_momentum_constraint_of_one_value_for_the_slice() {
    let gravity = flat_field(&[oblique()]);
    let k = CausalTensor::from_vec(SHEAR.to_vec(), &[3, 3]);
    let j = CausalTensor::from_vec(vec![1.0, -2.0, 0.0], &[3]);
    let m = gravity.momentum_constraint_field(&k, Some(&j)).unwrap();
    assert_eq!(m.shape(), &[3]);
    assert!((m.as_slice()[0] + 25.132741228718345).abs() < 1e-12);
    assert!((m.as_slice()[1] - 50.26548245743669).abs() < 1e-12);
    assert_eq!(m.as_slice()[2], 0.0);
}

/// Without the distance between the points the derivatives are unknown.
#[test]
fn test_momentum_constraint_refuses_fields_that_vary() {
    let uniform = CausalTensor::from_vec(SHEAR.repeat(2), &[2, 3, 3]);
    let mut varying = SHEAR.repeat(2);
    varying[17] += 1e-6;
    let varying = CausalTensor::from_vec(varying, &[2, 3, 3]);
    let mut other = oblique();
    other[3][3] += 1e-6;

    let same = flat_field(&[oblique(), oblique()]);
    assert_calculation_error(same.momentum_constraint_field(&varying, None));
    let different = flat_field(&[oblique(), other]);
    assert_calculation_error(different.momentum_constraint_field(&uniform, None));
}

#[test]
fn test_momentum_constraint_refuses_a_curvature_that_is_not_finite() {
    let gravity = flat_field(&[MINKOWSKI]);
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut k = SHEAR.to_vec();
        k[4] = value;
        let k = CausalTensor::from_vec(k, &[3, 3]);
        assert_calculation_error(gravity.momentum_constraint_field(&k, None));
    }
}

#[test]
fn test_momentum_constraint_refuses_an_extrinsic_curvature_of_another_shape() {
    let gravity = flat_field(&[MINKOWSKI]);
    for shape in [&[2, 3][..], &[9], &[1, 2, 3], &[2, 3, 3], &[1, 1, 3, 3]] {
        assert_dimension_mismatch(
            gravity.momentum_constraint_field(&CausalTensor::zeros(shape), None),
        );
    }
}

#[test]
fn test_momentum_constraint_refuses_a_matter_momentum_of_another_size() {
    let gravity = flat_field(&[MINKOWSKI, MINKOWSKI]);
    let k = CausalTensor::zeros(&[2, 3, 3]);
    let j = CausalTensor::zeros(&[3]);
    assert_dimension_mismatch(gravity.momentum_constraint_field(&k, Some(&j)));
}

#[test]
fn test_momentum_constraint_refuses_a_singular_spatial_metric() {
    let gravity = flat_field(&[[[0.0; 4]; 4]]);
    assert_numerical_instability(
        gravity.momentum_constraint_field(&CausalTensor::zeros(&[3, 3]), None),
    );
}

#[test]
fn test_momentum_constraint_refuses_a_metric_of_another_shape() {
    for shape in [&[24][..], &[6, 2, 2]] {
        let gravity = field_on(
            1,
            CausalTensor::from_vec(vec![1.0; 24], shape),
            CausalTensor::zeros(&[1, 4, 4, 6]),
        );
        assert_dimension_mismatch(
            gravity.momentum_constraint_field(&CausalTensor::zeros(&[3, 3]), None),
        );
    }
}

/// Values that agree to the last digits count as uniform at every magnitude.
#[test]
fn test_momentum_constraint_accepts_rounding_between_points() {
    let gravity = flat_field(&[oblique(), oblique()]);
    for scale in [1e-6, 1e6] {
        let mut k = SHEAR.map(|x| scale * x).repeat(2);
        k[17] *= 1.0 + 4.0 * f64::EPSILON;
        let k = CausalTensor::from_vec(k, &[2, 3, 3]);
        assert!(gravity.momentum_constraint_field(&k, None).is_ok());
    }
}

#[test]
fn test_momentum_constraint_refuses_a_matter_momentum_out_of_range() {
    let gravity = flat_field(&[MINKOWSKI]);
    let k = CausalTensor::from_vec(SHEAR.to_vec(), &[3, 3]);
    // 8π times the last value overflows.
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e308] {
        let j = CausalTensor::from_vec(vec![0.0, value, 0.0], &[3]);
        assert_numerical_instability(gravity.momentum_constraint_field(&k, Some(&j)));
    }
}
