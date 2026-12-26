/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! DEC diagnostic tests: energy convergence to the analytic Taylor–Green
//! value over the refinement ladder, enstrophy of a constant field, the
//! helicity dimension guard and the helical ABC value, max speed, and
//! every error branch.

use deep_causality_algebra::RealField;
use deep_causality_cfd::{
    CfdScalar, dec_divergence_residual, dec_enstrophy, dec_helicity, dec_kinetic_energy,
    dec_max_speed, dec_sample_velocity,
};
use deep_causality_num::{BFloat16, Float106, FromPrimitive};
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    ChainComplex, CubicalReggeGeometry, CutCellRegistry, LatticeComplex, Manifold, Primitive,
};

fn unit_manifold2<R>(n: usize) -> Manifold<LatticeComplex<2, R>, R>
where
    R: RealField + FromPrimitive,
{
    let lattice: LatticeComplex<2, R> = LatticeComplex::square_torus(n);
    let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![R::zero(); total], vec![total]).unwrap();
    let metric: CubicalReggeGeometry<2, R> = CubicalReggeGeometry::unit();
    Manifold::from_cubical_with_metric(lattice, data, metric, 0)
}

fn unit_manifold3(n: usize) -> Manifold<LatticeComplex<3, f64>, f64> {
    let lattice: LatticeComplex<3, f64> = LatticeComplex::cubic_torus(n);
    let total: usize = (0..=3).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    let metric: CubicalReggeGeometry<3, f64> = CubicalReggeGeometry::unit();
    Manifold::from_cubical_with_metric(lattice, data, metric, 0)
}

/// The sampled 2D Taylor–Green edge form at precision `R`.
fn tg_edge_form<R>(manifold: &Manifold<LatticeComplex<2, R>, R>, n: usize) -> CausalTensor<R>
where
    R: RealField
        + deep_causality_par::MaybeParallel
        + FromPrimitive
        + Default
        + PartialEq
        + core::fmt::Debug
        + core::fmt::Display,
{
    let k = 2.0 * std::f64::consts::PI / (n as f64);
    let n0 = manifold.complex().num_cells(0);
    let mut vertex = vec![R::zero(); 2 * n0];
    for (vi, v) in manifold.complex().iter_cells(0).enumerate() {
        let (x, y) = (v.position()[0] as f64, v.position()[1] as f64);
        vertex[2 * vi] = R::from_f64((k * x).sin() * (k * y).cos()).unwrap();
        vertex[2 * vi + 1] = R::from_f64(-(k * x).cos() * (k * y).sin()).unwrap();
    }
    let t = CausalTensor::new(vertex, vec![2 * n0]).unwrap();
    manifold.de_rham(&t).unwrap()
}

/// Kinetic energy of the sampled TG field converges to the analytic
/// `E = n²/4` at the discretization order over the ladder.
#[test]
fn tg_energy_converges_to_analytic_value() {
    let mut rel_errors = Vec::new();
    for n in [8usize, 16, 32] {
        let manifold = unit_manifold2::<f64>(n);
        let u = tg_edge_form(&manifold, n);
        let e = dec_kinetic_energy(&manifold, &u).unwrap();
        let analytic = (n * n) as f64 / 4.0;
        rel_errors.push((e - analytic).abs() / analytic);
    }
    assert!(
        rel_errors[1] < rel_errors[0] / 3.0 && rel_errors[2] < rel_errors[1] / 3.0,
        "TG energy not second order: {rel_errors:?}"
    );
}

/// A constant (harmonic mean-flow) field has zero vorticity, hence zero
/// enstrophy, exactly.
#[test]
fn enstrophy_of_constant_field_is_zero() {
    let manifold = unit_manifold2::<f64>(8);
    let n1 = manifold.complex().num_cells(1);
    let constant = CausalTensor::new(vec![0.7; n1], vec![n1]).unwrap();
    let z = dec_enstrophy(&manifold, &constant).unwrap();
    assert_eq!(z, 0.0);
}

/// Helicity is rejected on a 2D manifold with a dimension-naming error.
#[test]
fn helicity_rejected_in_2d() {
    let manifold = unit_manifold2::<f64>(6);
    let n1 = manifold.complex().num_cells(1);
    let u = CausalTensor::new(vec![0.1; n1], vec![n1]).unwrap();
    let err = dec_helicity(&manifold, &u).unwrap_err();
    assert!(err.to_string().contains("3D"), "{err}");
}

/// The ABC flow is Beltrami, `∇×u = k u`, with mean `|u|² = 3`, so its helicity is `3 k n³` on the
/// unit lattice, to second order.
#[test]
fn abc_flow_helicity_converges_to_its_analytic_value() {
    let errors = [8usize, 16, 32].map(abc_helicity_error);
    for pair in errors.windows(2) {
        let order = (pair[0] / pair[1]).log2();
        assert!(
            (order - 2.0).abs() < 0.2,
            "order {order}, errors {errors:?}"
        );
    }
}

fn abc_helicity_error(n: usize) -> f64 {
    let manifold = unit_manifold3(n);
    let k = 2.0 * std::f64::consts::PI / (n as f64);
    let n0 = manifold.complex().num_cells(0);
    let mut vertex = vec![0.0; 3 * n0];
    for (vi, v) in manifold.complex().iter_cells(0).enumerate() {
        let p = v.position();
        let (x, y, z) = (p[0] as f64, p[1] as f64, p[2] as f64);
        vertex[3 * vi] = (k * z).sin() + (k * y).cos();
        vertex[3 * vi + 1] = (k * x).sin() + (k * z).cos();
        vertex[3 * vi + 2] = (k * y).sin() + (k * x).cos();
    }
    let t = CausalTensor::new(vertex, vec![3 * n0]).unwrap();
    let u = manifold.de_rham(&t).unwrap();
    let h = dec_helicity(&manifold, &u).unwrap();
    let exact = 3.0 * k * (n * n * n) as f64;
    (h / exact - 1.0).abs()
}

/// Divergence residual of an exactly divergence-free shear field is zero.
#[test]
fn divergence_residual_of_shear_field_is_zero() {
    let manifold = unit_manifold2::<f64>(8);
    let complex = manifold.complex();
    let n1 = complex.num_cells(1);
    let k = 2.0 * std::f64::consts::PI / 8.0;
    let mut edge = vec![0.0; n1];
    for (i, cell) in complex.iter_cells(1).enumerate() {
        if cell.orientation().trailing_zeros() as usize == 0 {
            edge[i] = (k * cell.position()[1] as f64).sin();
        }
    }
    let u = CausalTensor::new(edge, vec![n1]).unwrap();
    let r = dec_divergence_residual(&manifold, &u).unwrap();
    assert!(
        r < 1e-14,
        "shear field must be exactly divergence-free, got {r}"
    );
}

// ---------------------------------------------------------------------------
// Error branches
// ---------------------------------------------------------------------------

#[test]
fn wrong_length_is_rejected_by_every_diagnostic() {
    let manifold = unit_manifold2::<f64>(6);
    let bad = CausalTensor::new(vec![0.0; 3], vec![3]).unwrap();

    assert!(dec_kinetic_energy(&manifold, &bad).is_err());
    assert!(dec_enstrophy(&manifold, &bad).is_err());
    assert!(dec_divergence_residual(&manifold, &bad).is_err());
    assert!(dec_max_speed(&manifold, &bad).is_err());

    let manifold3 = unit_manifold3(4);
    assert!(dec_helicity(&manifold3, &bad).is_err());
}

#[test]
fn metric_free_manifold_is_rejected() {
    let lattice: LatticeComplex<2, f64> = LatticeComplex::square_torus(6);
    let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();
    let n1 = lattice.num_cells(1);
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    let manifold = Manifold::from_cubical(lattice, data, 0);
    let u = CausalTensor::new(vec![0.1; n1], vec![n1]).unwrap();

    assert!(dec_kinetic_energy(&manifold, &u).is_err());
    assert!(dec_max_speed(&manifold, &u).is_err());
}

/// `dec_sample_velocity` needs a single per-axis spacing to place vertices in
/// physical space; a per-edge (non-axis-aligned) geometry has no such spacing
/// and is rejected with a `TopologyError` naming the requirement.
#[test]
fn sample_velocity_rejects_non_axis_aligned_geometry() {
    let lattice: LatticeComplex<2, f64> = LatticeComplex::square_torus(6);
    let n1 = lattice.num_cells(1);
    let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    // A per-edge geometry is a valid metric but not axis-aligned.
    let metric = CubicalReggeGeometry::<2, f64>::from_edge_lengths(vec![1.0; n1]);
    let manifold = Manifold::from_cubical_with_metric(lattice, data, metric, 0);

    let u = CausalTensor::new(vec![0.1; n1], vec![n1]).unwrap();
    let err = dec_sample_velocity(&manifold, &u, &[0.5, 0.5]).unwrap_err();
    assert!(err.to_string().contains("axis-aligned"), "{err}");
}

// ---------------------------------------------------------------------------
// Closed forms on unequal spacings, periodic and wall-bounded
// ---------------------------------------------------------------------------

/// The four scalars the solver supports. The values used below are exact in each of them.
macro_rules! at_every_precision {
    ($check:ident) => {
        $check::<f32>();
        $check::<f64>();
        $check::<Float106>();
        $check::<BFloat16>();
    };
}

trait Scalar: CfdScalar + Into<f64> {}
impl<R: CfdScalar + Into<f64>> Scalar for R {}

fn lift<R: Scalar>(x: f64) -> R {
    R::from_f64(x).unwrap()
}

fn lattice<const D: usize, R: Scalar>(
    shape: [usize; D],
    periodic: [bool; D],
    dx: [f64; D],
) -> Manifold<LatticeComplex<D, R>, R> {
    let lattice = LatticeComplex::<D, R>::new(shape, periodic);
    let total: usize = (0..=D).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![R::zero(); total], vec![total]).unwrap();
    let metric = CubicalReggeGeometry::per_axis(dx.map(lift));
    Manifold::from_cubical_with_metric(lattice, data, metric, 0)
}

/// The de Rham image of a velocity given at the physical vertex positions.
fn edges_of<const D: usize, R: Scalar>(
    m: &Manifold<LatticeComplex<D, R>, R>,
    dx: [f64; D],
    f: impl Fn([f64; D]) -> [f64; D],
) -> CausalTensor<R> {
    let values: Vec<R> = m
        .complex()
        .iter_cells(0)
        .flat_map(|v| f(std::array::from_fn(|a| v.position()[a] as f64 * dx[a])).map(lift))
        .collect();
    let len = values.len();
    m.de_rham(&CausalTensor::new(values, vec![len]).unwrap())
        .unwrap()
}

/// Uniform flow `(3, 4)` in a `3 × 2` box: `E = ½·25·6`, `max|u| = 5`, no vorticity.
#[test]
fn a_uniform_flow_has_its_exact_energy_and_speed() {
    fn check<R: Scalar>() {
        for periodic in [[true, true], [true, false], [false, false]] {
            let dx = [0.5, 0.25];
            let shape = [
                if periodic[0] { 6 } else { 7 },
                if periodic[1] { 8 } else { 9 },
            ];
            let m = lattice::<2, R>(shape, periodic, dx);
            let u = edges_of(&m, dx, |_| [3.0, 4.0]);
            let tol = 64.0 * <R as Into<f64>>::into(R::epsilon());
            let energy: f64 = dec_kinetic_energy(&m, &u).unwrap().into();
            let speed: f64 = dec_max_speed(&m, &u).unwrap().into();
            assert!(
                (energy / 75.0 - 1.0).abs() < tol,
                "{periodic:?}: E = {energy}"
            );
            assert!(
                (speed / 5.0 - 1.0).abs() < tol,
                "{periodic:?}: max|u| = {speed}"
            );
        }
    }
    at_every_precision!(check);
}

/// The shear `u = (2z, 0, 0)` has vorticity 2 everywhere: `Z = ½·4·V` in a walled box.
#[test]
fn a_linear_shear_has_its_exact_enstrophy() {
    fn check<R: Scalar>() {
        let dx = [0.5, 0.25, 1.0];
        let m = lattice::<3, R>([3, 5, 4], [false; 3], dx);
        let u = edges_of(&m, dx, |x| [2.0 * x[2], 0.0, 0.0]);
        let z: f64 = dec_enstrophy(&m, &u).unwrap().into();
        let volume = (2.0 * 0.5) * (4.0 * 0.25) * 3.0;
        let tol = 64.0 * <R as Into<f64>>::into(R::epsilon());
        assert!((z / (2.0 * volume) - 1.0).abs() < tol, "Z = {z}");
    }
    at_every_precision!(check);
}

/// The Beltrami wave `(sin kz, cos kz, 0)` has `∇×u = k u`, so `H = k V`; its mirror image has `−k V`.
#[test]
fn helicity_changes_sign_with_the_handedness() {
    let (cells, dx) = ([4, 5, 48], [0.5, 0.3, 0.125]);
    let m = lattice::<3, f64>(cells, [true; 3], dx);
    let k = std::f64::consts::TAU / (48.0 * dx[2]);
    let volume = (4.0 * 0.5) * (5.0 * 0.3) * (48.0 * 0.125);
    for hand in [1.0, -1.0] {
        let u = edges_of(&m, dx, |x| [hand * (k * x[2]).sin(), (k * x[2]).cos(), 0.0]);
        let h = dec_helicity(&m, &u).unwrap();
        assert!((h / (hand * k * volume) - 1.0).abs() < 5e-3, "H = {h}");
    }
}

/// `u = (1 + 2y, 3 − 4x)`: each component is linear across its own axis, which the edge averages and
/// the multilinear sample reproduce at every point of the box, corners included.
#[test]
fn sampling_reproduces_a_linear_field() {
    fn check<R: Scalar>() {
        let dx = [0.5, 0.25];
        let m = lattice::<2, R>([5, 7], [false, false], dx);
        let field = |x: [f64; 2]| [1.0 + 2.0 * x[1], 3.0 - 4.0 * x[0]];
        let u = edges_of(&m, dx, field);
        for p in [
            [0.0, 0.0],
            [2.0, 1.5],
            [0.125, 0.0625],
            [1.375, 1.3125],
            [2.0, 0.75],
        ] {
            let got = dec_sample_velocity(&m, &u, &p.map(lift)).unwrap();
            for (g, want) in got.into_iter().zip(field(p)) {
                let g: f64 = g.into();
                let tol = 64.0 * <R as Into<f64>>::into(R::epsilon());
                assert!(
                    (g - want).abs() <= tol * 8.0,
                    "at {p:?}: {g}, expected {want}"
                );
            }
        }
    }
    at_every_precision!(check);
}

/// A field without symmetry on a `4 × 1.5` torus.
fn irregular(m: &Manifold<LatticeComplex<2, f64>, f64>, dx: [f64; 2]) -> CausalTensor<f64> {
    edges_of(m, dx, |x| {
        let (i, j) = ((x[0] / dx[0]).round(), (x[1] / dx[1]).round());
        [(7.0 * i + 3.0 * j) % 5.0, (2.0 * i + 5.0 * j * j) % 7.0]
    })
}

#[test]
fn sampling_is_periodic_along_a_periodic_axis() {
    let dx = [0.5, 0.25];
    let m = lattice::<2, f64>([8, 6], [true, true], dx);
    let u = irregular(&m, dx);
    for p in [[0.2, 0.1], [3.8, 0.1], [0.3, 1.4], [3.9, 1.45]] {
        let home = dec_sample_velocity(&m, &u, &p).unwrap();
        for (a, b) in [
            (1.0, 0.0),
            (0.0, 1.0),
            (-1.0, 0.0),
            (0.0, -1.0),
            (-3.0, 2.0),
        ] {
            let q = [p[0] + a * 4.0, p[1] + b * 1.5];
            let moved = dec_sample_velocity(&m, &u, &q).unwrap();
            for (x, y) in home.iter().zip(&moved) {
                assert!((x - y).abs() < 1e-12, "{p:?}: {home:?}, {q:?}: {moved:?}");
            }
        }
    }
    // Halfway across the seam both sides weigh the same.
    let mid = dec_sample_velocity(&m, &u, &[3.75, 0.5]).unwrap();
    let (last, first) = (
        dec_sample_velocity(&m, &u, &[3.5, 0.5]).unwrap(),
        dec_sample_velocity(&m, &u, &[0.0, 0.5]).unwrap(),
    );
    for c in 0..2 {
        assert!((mid[c] - 0.5 * (last[c] + first[c])).abs() < 1e-12);
    }
}

/// Outside an open boundary the corners contribute zero, on the low side as on the high side.
#[test]
fn sampling_fades_to_zero_outside_an_open_boundary() {
    let dx = [0.5, 0.25];
    let m = lattice::<2, f64>([5, 7], [false, false], dx);
    let u = edges_of(&m, dx, |_| [1.0, -2.0]);
    for (p, weight) in [
        ([-0.125, 0.5], 0.75),
        ([2.125, 0.5], 0.75),
        ([1.0, -0.0625], 0.75),
        ([1.0, 1.5625], 0.75),
        ([-0.5, 0.5], 0.0),
        ([2.5, 0.5], 0.0),
        ([-7.0, 0.5], 0.0),
        ([1.0, 1e30], 0.0),
    ] {
        let got = dec_sample_velocity(&m, &u, &p).unwrap();
        assert!(
            (got[0] - weight).abs() < 1e-12 && (got[1] + 2.0 * weight).abs() < 1e-12,
            "at {p:?}: {got:?}, expected weight {weight}"
        );
    }
}

#[test]
fn sampling_refuses_a_non_finite_point() {
    let m = lattice::<2, f64>([5, 6], [false, true], [0.5, 0.25]);
    let u = edges_of(&m, [0.5, 0.25], |_| [1.0, 2.0]);
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        for p in [[bad, 0.5], [0.5, bad]] {
            assert!(dec_sample_velocity(&m, &u, &p).is_err(), "{p:?}");
        }
    }
}

/// One non-finite edge is reported, not skipped by the maximum.
#[test]
fn a_non_finite_field_is_reported_by_the_maxima() {
    let m = lattice::<2, f64>([5, 6], [false, true], [0.5, 0.25]);
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut edges = vec![0.1; m.complex().num_cells(1)];
        edges[7] = bad;
        let len = edges.len();
        let u = CausalTensor::new(edges, vec![len]).unwrap();
        assert!(dec_max_speed(&m, &u).is_err(), "{bad}");
        assert!(dec_divergence_residual(&m, &u).is_err(), "{bad}");
    }
}

/// A single unit edge integral on the torus: `δu♭ = ∓1/dx²` at its two ends.
#[test]
fn divergence_residual_of_one_edge_is_its_flux_over_the_cell() {
    let m = lattice::<2, f64>([6, 5], [true, true], [0.5, 0.25]);
    for (axis_bit, expected) in [(1, 4.0), (2, 16.0)] {
        for sign in [1.0, -1.0] {
            let edges: Vec<f64> = m
                .complex()
                .iter_cells(1)
                .map(|c| {
                    if c.orientation() == axis_bit && *c.position() == [2, 3] {
                        sign
                    } else {
                        0.0
                    }
                })
                .collect();
            let len = edges.len();
            let u = CausalTensor::new(edges, vec![len]).unwrap();
            let r = dec_divergence_residual(&m, &u).unwrap();
            assert!(
                (r - expected).abs() < 1e-12,
                "residual {r}, expected {expected}"
            );
        }
    }
}

#[test]
fn a_per_edge_metric_shorter_than_the_edge_set_is_refused() {
    let lattice: LatticeComplex<3, f64> = LatticeComplex::cubic_torus(3);
    let n1 = lattice.num_cells(1);
    let total: usize = (0..=3).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    let metric = CubicalReggeGeometry::<3, f64>::from_edge_lengths(vec![1.0; n1 - 1]);
    let m = Manifold::from_cubical_with_metric(lattice, data, metric, 0);
    let u = CausalTensor::new(vec![0.1; n1], vec![n1]).unwrap();
    for result in [
        dec_kinetic_energy(&m, &u),
        dec_enstrophy(&m, &u),
        dec_helicity(&m, &u),
        dec_max_speed(&m, &u),
        dec_divergence_residual(&m, &u),
    ] {
        let err = result.unwrap_err();
        assert!(err.to_string().contains("80 edge lengths"), "{err}");
    }
}

/// `m` with the body `body` cut out of it.
fn cut_out<const D: usize>(
    m: Manifold<LatticeComplex<D, f64>, f64>,
    body: Primitive<D, f64>,
    merging: Option<f64>,
) -> Manifold<LatticeComplex<D, f64>, f64> {
    let (lattice, metric) = (m.complex().clone(), m.metric().unwrap().clone());
    let mut registry = CutCellRegistry::from_primitive(&lattice, &metric, &body).unwrap();
    if let Some(floor) = merging {
        registry = registry.with_cell_merging(floor);
    }
    let total: usize = (0..=D).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    Manifold::from_cubical_with_metric(lattice, data, metric.with_cut_cells(registry), 0)
}

#[test]
fn the_maximum_speed_ignores_the_values_inside_a_body() {
    // On the periodic lattice the disk crosses the seam; on the open one it stands on a wall.
    for (periodic, center) in [([true, true], [0.1, 0.2]), ([false, false], [2.3, 0.0])] {
        for merging in [None, Some(0.5)] {
            let dx = [0.5, 0.4];
            let m = lattice::<2, f64>([12, 13], periodic, dx);
            let m = cut_out(m, Primitive::ball(center, 1.3), merging);
            let mut u = edges_of(&m, dx, |_| [3.0, 4.0]).into_vec();
            let solid = m
                .metric()
                .unwrap()
                .cut_registry()
                .unwrap()
                .solid_incident_edges(m.complex());
            assert!(!solid.is_empty());
            for edge in solid {
                u[edge] = 100.0;
            }
            let len = u.len();
            let u = CausalTensor::new(u, vec![len]).unwrap();
            let speed = dec_max_speed(&m, &u).unwrap();
            assert!(
                (speed - 5.0).abs() < 1e-12,
                "{periodic:?}, merging {merging:?}: max|u| = {speed}"
            );
        }
    }
}

/// `u = (y, 0)` over a floor between two grid lines: the maximum is on the domain wall. Below the
/// floor, `u = (−10y, 0)` with `y` from the floor counts only on lines in the fluid.
#[test]
fn the_maximum_speed_counts_the_domain_walls_next_to_a_body() {
    let dx = [0.5, 0.25];
    for floor in [0.55, 0.7] {
        let m = lattice::<2, f64>([5, 9], [false, false], dx);
        let m = cut_out(m, Primitive::halfspace([0.0, 1.0], floor), None);
        let u = edges_of(&m, dx, |x| {
            let y = x[1] - floor;
            [if y > 0.0 { y } else { -10.0 * y }, 0.0]
        });
        let speed = dec_max_speed(&m, &u).unwrap();
        assert!((speed - (2.0 - floor)).abs() < 1e-12, "max|u| = {speed}");
    }
}

/// The floor lies in a cell four times as high as the one above it, a quarter below the grid line
/// `y = 4`. The line is in the fluid, although less than half of the volume around it is.
#[test]
fn the_maximum_speed_counts_a_grid_line_in_the_fluid_of_a_graded_grid() {
    let lattice = LatticeComplex::<2, f64>::new([4, 4], [false, false]);
    let lengths: Vec<f64> = lattice
        .iter_cells(1)
        .map(|e| {
            if e.orientation() == 2 && e.position()[1] == 0 {
                4.0
            } else {
                1.0
            }
        })
        .collect();
    let metric = CubicalReggeGeometry::from_edge_lengths(lengths);
    let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    let m = Manifold::from_cubical_with_metric(lattice, data, metric, 0);
    let m = cut_out(m, Primitive::halfspace([0.0, 1.0], 3.0), None);
    let u: Vec<f64> = m
        .complex()
        .iter_cells(1)
        .map(|e| match (e.orientation(), e.position()[1]) {
            (1, line) => [100.0, 5.0, 1.0, 1.0][line],
            _ => 0.0,
        })
        .collect();
    let len = u.len();
    let speed = dec_max_speed(&m, &CausalTensor::new(u, vec![len]).unwrap()).unwrap();
    assert!((speed - 5.0).abs() < 1e-12, "max|u| = {speed}");
}
