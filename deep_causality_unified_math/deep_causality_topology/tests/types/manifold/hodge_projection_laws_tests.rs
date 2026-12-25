/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Laws of the Poisson-based projections: the Hodge decomposition at every grade, the plain Leray
//! projection, and the open and weighted projections, on random fields over anisotropic, graded
//! and walled metrics in 2D and 3D.

use deep_causality_linear::cg_solve;
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    ChainComplex, CubicalReggeGeometry, CutCell, CutCellRegistry, CutConstraintKind,
    CutFaceConstraint, HodgeDecomposeOptions, LatticeComplex, Manifold,
};

type Lattice<const D: usize> = LatticeComplex<D, f64>;
type Cubical<const D: usize> = Manifold<Lattice<D>, f64>;

fn manifold<const D: usize>(
    lattice: Lattice<D>,
    metric: CubicalReggeGeometry<D, f64>,
) -> Cubical<D> {
    let total: usize = (0..=D).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).expect("lengths agree");
    Manifold::from_cubical_with_metric(lattice, data, metric, 0)
}

fn random(len: usize, seed: u64) -> CausalTensor<f64> {
    let mut state = seed;
    let data = (0..len)
        .map(|_| {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            2.0 * ((state >> 11) as f64 / (1u64 << 53) as f64) - 1.0
        })
        .collect();
    CausalTensor::new(data, vec![len]).expect("lengths agree")
}

/// Distinct per-edge lengths in `[0.5, 1.5)`.
fn graded<const D: usize>(lattice: &Lattice<D>) -> CubicalReggeGeometry<D, f64> {
    let lengths = (0..lattice.num_cells(1))
        .map(|i| 0.5 + ((i * 37 + 11) % 101) as f64 / 101.0)
        .collect();
    CubicalReggeGeometry::from_edge_lengths(lengths)
}

fn tight() -> HodgeDecomposeOptions<f64> {
    HodgeDecomposeOptions {
        tolerance: Some(1e-13),
        max_iterations: Some(2000),
    }
}

fn sup(v: &[f64]) -> f64 {
    v.iter().fold(0.0, |m, x| m.max(x.abs()))
}

fn masses<const D: usize>(m: &Cubical<D>, k: usize) -> Vec<f64> {
    m.hodge_star_of(&vec![1.0; m.complex().num_cells(k)], k)
        .into_vec()
}

fn inner(a: &[f64], mass: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(mass).zip(b).map(|((x, m), y)| x * m * y).sum()
}

// ---------------------------------------------------------------------------
// Hodge decomposition
// ---------------------------------------------------------------------------

/// Decomposes a random form at every grade, checks each part against its defining equations, and
/// returns the harmonic parts by grade.
fn assert_decomposition_laws<const D: usize>(m: &Cubical<D>, what: &str) -> Vec<Vec<f64>> {
    let mut harmonics = Vec::new();
    for k in 0..=D {
        let form = random(m.complex().num_cells(k), 71 + k as u64);
        let parts = m
            .hodge_decompose_opts(&form, k, &tight())
            .expect("the solve converges");
        let (a, b, h) = (
            parts.exact().as_slice(),
            parts.co_exact().as_slice(),
            parts.harmonic().as_slice(),
        );
        for (i, w) in form.as_slice().iter().enumerate() {
            assert!(
                (a[i] + b[i] + h[i] - w).abs() <= 1e-14,
                "{what}: sum, k={k}"
            );
        }
        assert_eq!(sup(a) > 0.1, k > 0, "{what}: exact part at k={k}");
        assert_eq!(sup(b) > 0.1, k < D, "{what}: co-exact part at k={k}");
        // Residuals of a solve to 1e-13 on forms of size one with operators below 50.
        for closed in [a, h] {
            let d = m.exterior_derivative_of(closed, k);
            assert!(sup(d.as_slice()) <= 1e-9, "{what}: d at k={k}");
        }
        for coclosed in [b, h] {
            let delta = m.codifferential_of(coclosed, k);
            assert!(sup(delta.as_slice()) <= 1e-9, "{what}: δ at k={k}");
        }
        let mass = masses(m, k);
        for (x, y) in [(a, b), (a, h), (b, h)] {
            assert!(
                inner(x, &mass, y).abs() <= 1e-9,
                "{what}: orthogonal, k={k}"
            );
        }
        harmonics.push(h.to_vec());
    }
    harmonics
}

/// The harmonic forms of a flat torus are the constant ones, so the harmonic part is the mean over
/// the cells of each orientation.
fn assert_harmonic_part_is_the_mean<const D: usize>(m: &Cubical<D>, harmonics: &[Vec<f64>]) {
    for (k, h) in harmonics.iter().enumerate() {
        let form = random(m.complex().num_cells(k), 71 + k as u64);
        let orientations: Vec<u32> = m.complex().iter_cells(k).map(|c| c.orientation()).collect();
        for (i, o) in orientations.iter().enumerate() {
            let same: Vec<f64> = orientations
                .iter()
                .zip(form.as_slice())
                .filter(|(p, _)| *p == o)
                .map(|(_, x)| *x)
                .collect();
            let mean = same.iter().sum::<f64>() / same.len() as f64;
            assert!((h[i] - mean).abs() <= 1e-9, "k={k}, cell {i}: {}", h[i]);
        }
    }
}

#[test]
fn decomposition_on_a_flat_torus_leaves_the_mean_of_each_component() {
    let m = manifold(
        Lattice::<2>::torus([5, 4]),
        CubicalReggeGeometry::per_axis([0.7, 1.6]),
    );
    let h = assert_decomposition_laws(&m, "2D torus");
    assert_harmonic_part_is_the_mean(&m, &h);

    let m = manifold(
        Lattice::<3>::torus([3, 4, 5]),
        CubicalReggeGeometry::per_axis([0.7, 1.6, 1.1]),
    );
    let h = assert_decomposition_laws(&m, "3D torus");
    assert_harmonic_part_is_the_mean(&m, &h);
}

#[test]
fn decomposition_on_a_graded_mesh_has_the_harmonic_space_of_its_topology() {
    // A box is contractible: only the constant functions are harmonic.
    let lattice = Lattice::<2>::open([5, 4]);
    let metric = graded(&lattice);
    let h = assert_decomposition_laws(&manifold(lattice, metric), "2D graded box");
    assert!(h[0].iter().all(|x| (x - h[0][0]).abs() <= 1e-9));
    assert!(sup(&h[0]) > 1e-3);
    assert!(sup(&h[1]) <= 1e-9 && sup(&h[2]) <= 1e-9);

    // A cylinder carries one harmonic 1-form.
    let lattice = Lattice::<3>::new([4, 3, 3], [true, false, false]);
    let metric = graded(&lattice);
    let h = assert_decomposition_laws(&manifold(lattice, metric), "3D graded cylinder");
    assert!(sup(&h[1]) > 1e-3);
    assert!(sup(&h[2]) <= 1e-9 && sup(&h[3]) <= 1e-9);
}

// ---------------------------------------------------------------------------
// Plain Leray projection
// ---------------------------------------------------------------------------

fn assert_leray_laws<const D: usize>(m: &Cubical<D>, what: &str) {
    let field = random(m.complex().num_cells(1), 17);
    let p = m
        .leray_project_opts(&field, &tight())
        .expect("the solve converges");
    let (u, phi) = (p.projected().as_slice(), p.potential().as_slice());

    let div = m.codifferential_of(u, 1);
    assert!(
        sup(div.as_slice()) <= 1e-9,
        "{what}: δu = {}",
        sup(div.as_slice())
    );
    let grad = m.exterior_derivative_of(phi, 0);
    assert!(
        sup(grad.as_slice()) > 0.1,
        "{what}: the gradient part is present"
    );
    for ((f, u), g) in field.as_slice().iter().zip(u).zip(grad.as_slice()) {
        assert!((f - u - g).abs() <= 1e-14, "{what}: ω = P(ω) + dφ");
    }
    assert!(phi.iter().sum::<f64>().abs() <= 1e-10, "{what}: gauge");
}

#[test]
fn leray_projection_splits_off_the_gradient_on_every_metric() {
    let per_axis = |shape, periodic| {
        manifold(
            Lattice::<3>::new(shape, periodic),
            CubicalReggeGeometry::per_axis([0.7, 1.6, 1.1]),
        )
    };
    // Extents 4, 5, 6 and 3 reach the radix-2, odd and mixed transform lengths.
    assert_leray_laws(&per_axis([4, 5, 6], [true, true, true]), "torus");
    assert_leray_laws(&per_axis([4, 5, 6], [false, false, false]), "box");
    assert_leray_laws(&per_axis([5, 3, 4], [true, false, false]), "duct");
    assert_leray_laws(&per_axis([3, 6, 5], [false, true, false]), "duct along y");
    assert_leray_laws(&per_axis([4, 3, 5], [false, true, true]), "channel");
    let lattice = Lattice::<3>::new([4, 3, 5], [false, true, true]);
    let metric = graded(&lattice);
    assert_leray_laws(&manifold(lattice, metric), "graded channel");
}

/// A body changes the mass of the edges around it; the projection solves on the masses in use.
#[test]
fn leray_projection_is_divergence_free_around_an_immersed_body() {
    for periodic in [[true, true], [true, false]] {
        let lattice = Lattice::<2>::new([6, 5], periodic);
        let centre = lattice
            .iter_cells(2)
            .position(|c| *c.position() == [2, 2])
            .expect("the cell exists");
        let mut body = CutCellRegistry::<2, f64>::new();
        body.insert(
            centre,
            CutCell::cut(1.12, 0.4, [[1.0, 1.0], [1.0, 1.0]], Vec::new()),
        );
        let metric = graded(&lattice).with_cut_cells(body);
        assert_leray_laws(&manifold(lattice, metric), "immersed body");
    }
}

/// The lowest mode of a long axis, in single precision: `−Δφ = λφ` with `λ` near `1e-6`.
#[test]
fn direct_poisson_solve_resolves_the_lowest_mode_of_a_long_axis_in_f32() {
    for periodic in [true, false] {
        let (n, step) = if periodic {
            (4096, core::f64::consts::TAU / 4096.0)
        } else {
            (2049, core::f64::consts::PI / 2048.0)
        };
        let lattice = LatticeComplex::<1, f32>::new([n], [periodic]);
        let mode = |i: usize| (step * i as f64).cos();
        let gradient: Vec<f32> = (0..lattice.num_cells(1))
            .map(|i| (mode(i + 1) - mode(i)) as f32)
            .collect();
        let edges = gradient.len();
        let data =
            CausalTensor::new(vec![0.0_f32; n + edges], vec![n + edges]).expect("lengths agree");
        let metric = CubicalReggeGeometry::per_axis([1.0_f32]);
        let m = Manifold::from_cubical_with_metric(lattice, data, metric, 0);
        let field = CausalTensor::new(gradient, vec![edges]).expect("lengths agree");
        let p = m.leray_project(&field).expect("the direct solve succeeds");
        let phi = p.potential().as_slice();
        // The rounding of the divided differences stays below 5e-3 in the lowest mode.
        let amplitude = 0.5 * f64::from(phi[0] - phi[n / 2]) * if periodic { 1.0 } else { 2.0 };
        assert!(
            (amplitude - 1.0).abs() <= 5e-3,
            "periodic {periodic}: amplitude {amplitude}"
        );
    }
}

// ---------------------------------------------------------------------------
// Open and weighted projections
// ---------------------------------------------------------------------------

struct Channel {
    m: Cubical<3>,
    zeroed: Vec<usize>,
    inflow: Vec<usize>,
    outlet: Vec<usize>,
}

/// A box with walls at both ends of `y`, inflow through the first `x`-edges and the outlet at the
/// last `x`-plane.
fn channel(metric: CubicalReggeGeometry<3, f64>) -> Channel {
    let m = manifold(Lattice::<3>::new([5, 4, 3], [false, false, true]), metric);
    let mut zeroed = Vec::new();
    let mut inflow = Vec::new();
    for (i, c) in m.complex().iter_cells(1).enumerate() {
        let p = c.position();
        let on_wall = p[1] == 0 || p[1] == 3;
        if c.orientation() != 0b010 && on_wall {
            zeroed.push(i);
        } else if c.orientation() == 0b001 && p[0] == 0 {
            inflow.push(i);
        }
    }
    let outlet = m
        .complex()
        .iter_cells(0)
        .enumerate()
        .filter(|(_, c)| c.position()[0] == 4)
        .map(|(i, _)| i)
        .collect();
    Channel {
        m,
        zeroed,
        inflow,
        outlet,
    }
}

fn metrics() -> [CubicalReggeGeometry<3, f64>; 2] {
    let lattice = Lattice::<3>::new([5, 4, 3], [false, false, true]);
    [
        CubicalReggeGeometry::per_axis([0.7, 1.6, 1.1]),
        graded(&lattice),
    ]
}

/// The largest `|δu|` over the vertices whose divergence the open projection controls: every
/// vertex off the inlet plane and off the outlet.
fn interior_divergence(c: &Channel, u: &[f64]) -> f64 {
    let div = c.m.codifferential_of(u, 1);
    c.m.complex()
        .iter_cells(0)
        .zip(div.as_slice())
        .filter(|(v, _)| v.position()[0] != 0 && v.position()[0] != 4)
        .fold(0.0, |acc, (_, d)| acc.max(d.abs()))
}

#[test]
fn open_projection_keeps_the_inflow_and_moves_free_edges_by_a_gradient() {
    for metric in metrics() {
        let c = channel(metric);
        let field = random(c.m.complex().num_cells(1), 23);
        let p =
            c.m.leray_project_open_opts(&field, &c.zeroed, &c.inflow, &c.outlet, &tight())
                .expect("the solve converges");
        let (u, phi) = (p.projected().as_slice(), p.potential().as_slice());

        assert!(interior_divergence(&c, u) <= 1e-9);
        assert!(c.zeroed.iter().all(|&e| u[e] == 0.0));
        assert!(c.inflow.iter().all(|&e| u[e] == field.as_slice()[e]));
        assert!(c.outlet.iter().all(|&v| phi[v] == 0.0));
        let grad = c.m.exterior_derivative_of(phi, 0);
        for (e, g) in grad.as_slice().iter().enumerate() {
            if !c.zeroed.contains(&e) && !c.inflow.contains(&e) {
                assert!((field.as_slice()[e] - u[e] - g).abs() <= 1e-14, "edge {e}");
            }
        }
    }
}

#[test]
fn weighted_projection_meets_its_rows_with_the_least_change_in_the_mass_norm() {
    for metric in metrics() {
        let c = channel(metric);
        let n1 = c.m.complex().num_cells(1);
        let field = random(n1, 23);
        let free: Vec<usize> = (0..n1)
            .filter(|e| !c.zeroed.contains(e) && !c.inflow.contains(e))
            .collect();
        let kind = CutConstraintKind::NoPenetration;
        // The second row spans an inflow edge and a zeroed edge besides its free ones.
        let rows = [
            CutFaceConstraint::new(
                vec![(free[20], 0.6), (free[41], -1.7), (free[57], 0.4)],
                0.35,
                1.0,
                kind,
            ),
            CutFaceConstraint::new(
                vec![
                    (free[8], 1.3),
                    (c.inflow[2], 2.1),
                    (c.zeroed[1], 5.0),
                    (free[30], 0.9),
                ],
                -0.8,
                1.0,
                kind,
            ),
        ];
        let p =
            c.m.leray_project_open_weighted_opts(
                &field,
                &c.zeroed,
                &c.inflow,
                &c.outlet,
                &rows,
                &tight(),
                None,
            )
            .expect("the solve converges");
        let (u, phi) = (p.projected().as_slice(), p.potential().as_slice());

        assert!(interior_divergence(&c, u) <= 1e-9);
        assert!(c.zeroed.iter().all(|&e| u[e] == 0.0));
        assert!(c.inflow.iter().all(|&e| u[e] == field.as_slice()[e]));
        for row in &rows {
            let value: f64 = row.entries().iter().map(|&(e, w)| w * u[e]).sum();
            assert!(
                (value - row.target()).abs() <= 1e-10,
                "Cᵀu = {value}, b = {}",
                row.target()
            );
        }
        // Stationarity: M(f − u − dφ) on the free edges is a combination of the rows, so it
        // vanishes off their support and is proportional to the weights on it.
        let mass = masses(&c.m, 1);
        let grad = c.m.exterior_derivative_of(phi, 0);
        let force = |e: usize| mass[e] * (field.as_slice()[e] - u[e] - grad.as_slice()[e]);
        let ratio = |e: usize, w: f64| force(e) / w;
        let first = ratio(free[20], 0.6);
        assert!(first.abs() > 1e-3);
        assert!((ratio(free[41], -1.7) - first).abs() <= 1e-10);
        assert!((ratio(free[57], 0.4) - first).abs() <= 1e-10);
        let second = ratio(free[8], 1.3);
        assert!(second.abs() > 1e-3);
        assert!((ratio(free[30], 0.9) - second).abs() <= 1e-10);
        let support = [free[20], free[41], free[57], free[8], free[30]];
        for &e in free.iter().filter(|e| !support.contains(e)) {
            assert!(force(e).abs() <= 1e-13, "edge {e}: {}", force(e));
        }
    }
}

/// A converged solve restarted from its own potential and multipliers takes no iterations, so it
/// succeeds within a budget that the cold solve exceeds.
#[test]
fn warm_starts_are_used_by_every_projection_that_accepts_them() {
    let [metric, _] = metrics();
    let c = channel(metric);
    let field = random(c.m.complex().num_cells(1), 23);
    let short = HodgeDecomposeOptions {
        tolerance: Some(1e-9),
        max_iterations: Some(2),
    };
    let free: Vec<usize> = (0..c.m.complex().num_cells(1))
        .filter(|e| !c.zeroed.contains(e) && !c.inflow.contains(e))
        .collect();
    let rows = [CutFaceConstraint::new(
        vec![(free[20], 0.6), (free[41], -1.7)],
        0.35,
        1.0,
        CutConstraintKind::Tangential,
    )];

    let full =
        c.m.leray_project_open_opts(&field, &c.zeroed, &c.inflow, &c.outlet, &tight())
            .expect("the solve converges");
    let open = |x0| {
        c.m.leray_project_open_warm_opts(&field, &c.zeroed, &c.inflow, &c.outlet, &short, x0)
    };
    assert!(open(None).is_err());
    let warm = open(Some(full.potential().as_slice())).expect("the guess solves the system");
    for (a, b) in warm
        .projected()
        .as_slice()
        .iter()
        .zip(full.projected().as_slice())
    {
        assert!((a - b).abs() <= 1e-7);
    }

    let full =
        c.m.leray_project_constrained_opts(&field, &c.zeroed, &tight())
            .expect("the solve converges");
    let constrained = |x0| {
        c.m.leray_project_constrained_warm_opts(&field, &c.zeroed, &short, x0)
    };
    assert!(constrained(None).is_err());
    assert!(constrained(Some(full.potential().as_slice())).is_ok());

    let (full, lambda) =
        c.m.leray_project_constrained_weighted_warm(&field, &c.zeroed, &rows, &tight(), None, None)
            .expect("the solve converges");
    assert_eq!(lambda.len(), 1);
    assert!(lambda[0].abs() > 1e-3);
    let phi = full.potential().as_slice();
    let weighted = |x0, l0| {
        c.m.leray_project_constrained_weighted_warm(&field, &c.zeroed, &rows, &short, x0, l0)
    };
    assert!(weighted(None, None).is_err());
    assert!(weighted(Some(phi), None).is_err());
    assert!(weighted(None, Some(lambda.as_slice())).is_err());
    let (_, again) = weighted(Some(phi), Some(&lambda)).expect("the guess solves the system");
    assert!((again[0] - lambda[0]).abs() <= 1e-7);
}

/// On a mesh whose lengths span four decades the diagonal of the operator varies as much, and the
/// projections converge within a budget that conjugate gradients without it exceeds.
#[test]
fn diagonal_preconditioning_keeps_the_iteration_count_down_on_a_stiff_mesh() {
    let lattice = Lattice::<2>::open([7, 6]);
    let lengths = (0..lattice.num_cells(1))
        .map(|i| 10.0_f64.powf(((i * 37 + 11) % 101) as f64 / 25.0 - 2.0))
        .collect();
    let m = manifold(lattice, CubicalReggeGeometry::from_edge_lengths(lengths));
    let field = random(m.complex().num_cells(1), 31);
    // The unweighted projections need at most 45 iterations and the weighted one 56; plain conjugate
    // gradients need more than 75, and a weighted solve without the edge masses in its row block 63.
    let budget = 59;
    let options = HodgeDecomposeOptions {
        tolerance: Some(1e-8),
        max_iterations: Some(budget),
    };

    let mass = masses(&m, 0);
    let weigh = |v: Vec<f64>| -> Vec<f64> { v.iter().zip(&mass).map(|(x, m)| x * m).collect() };
    let rhs = weigh(m.codifferential_of(field.as_slice(), 1).into_vec());
    let plain = cg_solve(
        |v: &[f64]| weigh(m.laplacian_of(v, 0).into_vec()),
        &rhs,
        1e-8,
        budget,
    );
    assert!(plain.is_err(), "the mesh is not stiff enough to tell");

    m.leray_project_opts(&field, &options)
        .expect("plain projection");
    m.leray_project_constrained_opts(&field, &[3], &options)
        .expect("constrained projection");
    let rows: Vec<_> = (4..m.complex().num_cells(1) - 1)
        .step_by(5)
        .map(|e| {
            CutFaceConstraint::new(
                vec![(e, 1.0), (e + 1, -0.5)],
                0.2,
                1.0,
                CutConstraintKind::Tangential,
            )
        })
        .collect();
    m.leray_project_constrained_weighted_opts(&field, &[3], &rows, &options, None)
        .expect("weighted projection");
}

/// The default tolerance is `1e-10`, or `100·ε` where the precision cannot reach that. The solve is
/// deterministic, so equal tolerances give equal bits.
#[test]
fn default_tolerance_is_1e_10_or_a_hundred_epsilon() {
    let lattice = Lattice::<2>::open([6, 5]);
    let metric = graded(&lattice);
    let m = manifold(lattice, metric);
    let field = random(m.complex().num_cells(1), 41);
    let at = |tolerance| {
        let options = HodgeDecomposeOptions {
            tolerance,
            max_iterations: None,
        };
        m.leray_project_opts(&field, &options)
            .expect("the solve converges")
            .potential()
            .clone()
    };
    assert_eq!(at(None), at(Some(1e-10)));
    assert_ne!(at(None), at(Some(100.0 * f64::EPSILON)));

    let lattice = LatticeComplex::<2, f32>::open([6, 5]);
    let edges = lattice.num_cells(1);
    let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();
    let lengths = (0..edges)
        .map(|i| 0.5 + ((i * 37 + 11) % 101) as f32 / 101.0)
        .collect();
    let data = CausalTensor::new(vec![0.0_f32; total], vec![total]).expect("lengths agree");
    let metric = CubicalReggeGeometry::from_edge_lengths(lengths);
    let m = Manifold::from_cubical_with_metric(lattice, data, metric, 0);
    let field: Vec<f32> = field.as_slice().iter().map(|&x| x as f32).collect();
    let field = CausalTensor::new(field, vec![edges]).expect("lengths agree");
    let at = |tolerance| {
        let options = HodgeDecomposeOptions {
            tolerance,
            max_iterations: None,
        };
        m.leray_project_opts(&field, &options)
            .expect("the solve converges")
            .potential()
            .clone()
    };
    assert_eq!(at(None), at(Some(100.0 * f32::EPSILON)));
    assert_ne!(at(None), at(Some(2.0 * f32::EPSILON)));
}

/// The largest difference between two slices of equal length.
fn distance(a: &[f64], b: &[f64]) -> f64 {
    assert_eq!(a.len(), b.len());
    a.iter()
        .zip(b)
        .fold(0.0, |acc, (x, y)| acc.max((x - y).abs()))
}

/// Multiplying a row and its target by one factor states the same constraint: the projection and
/// the multiplier, which belongs to the unit-norm row, stay the same. A row without weight states
/// nothing and is dropped.
#[test]
fn a_row_acts_through_its_direction_alone() {
    let [_, metric] = metrics();
    let c = channel(metric);
    let field = random(c.m.complex().num_cells(1), 23);
    let free: Vec<usize> = (0..c.m.complex().num_cells(1))
        .filter(|e| !c.zeroed.contains(e))
        .collect();
    let row = |factor: f64| {
        CutFaceConstraint::new(
            vec![(free[20], 0.6 * factor), (free[41], -1.7 * factor)],
            0.35 * factor,
            1.0,
            CutConstraintKind::Tangential,
        )
    };
    let solve = |rows: &[CutFaceConstraint<f64>]| {
        c.m.leray_project_constrained_weighted_warm(&field, &c.zeroed, rows, &tight(), None, None)
            .expect("the solve converges")
    };
    let (one, lambda) = solve(&[row(1.0)]);
    for rows in [vec![row(40.0)], vec![row(0.0), row(1.0)]] {
        let (other, multiplier) = solve(&rows);
        assert!(distance(other.projected().as_slice(), one.projected().as_slice()) <= 1e-10);
        assert!(distance(&multiplier, &lambda) <= 1e-10);
    }
    // Without a reference the potential is the one of zero mean.
    let phi = one.potential().as_slice();
    assert!(sup(phi) > 1e-2);
    assert!(phi.iter().sum::<f64>().abs() <= 1e-12 * phi.len() as f64);
}

/// With a reference the potential of the weighted projection vanishes there.
#[test]
fn weighted_open_potential_is_zero_at_the_outlet() {
    let [_, metric] = metrics();
    let c = channel(metric);
    let field = random(c.m.complex().num_cells(1), 23);
    let free: Vec<usize> = (0..c.m.complex().num_cells(1))
        .filter(|e| !c.zeroed.contains(e) && !c.inflow.contains(e))
        .collect();
    let row = CutFaceConstraint::new(
        vec![(free[20], 0.6), (free[41], -1.7)],
        0.35,
        1.0,
        CutConstraintKind::Tangential,
    );
    let p =
        c.m.leray_project_open_weighted_opts(
            &field,
            &c.zeroed,
            &c.inflow,
            &c.outlet,
            &[row],
            &tight(),
            None,
        )
        .expect("the solve converges");
    let phi = p.potential().as_slice();
    assert!(sup(phi) > 1e-2);
    assert!(c.outlet.iter().all(|&v| phi[v] == 0.0));
}

/// Each half of a weighted warm start counts by itself. Rows that the plain projection already
/// meets need no multipliers, so its potential alone solves the system. Rows that are the
/// circulations around faces change a divergence-free field without a potential, so the
/// multipliers alone solve it.
#[test]
fn either_half_of_a_weighted_warm_start_is_used() {
    let [metric, _] = metrics();
    let c = channel(metric);
    let field = random(c.m.complex().num_cells(1), 23);
    let short = HodgeDecomposeOptions {
        tolerance: Some(1e-9),
        max_iterations: Some(2),
    };
    let plain =
        c.m.leray_project_constrained_opts(&field, &c.zeroed, &tight())
            .expect("the solve converges");
    let u = plain.projected();
    let coboundary = c.m.complex().coboundary_matrix(1);
    let loops: Vec<Vec<(usize, f64)>> = (0..c.m.complex().num_cells(2))
        .map(|f| {
            (coboundary.row_indices()[f]..coboundary.row_indices()[f + 1])
                .map(|i| {
                    (
                        coboundary.col_indices()[i],
                        f64::from(coboundary.values()[i]),
                    )
                })
                .collect::<Vec<_>>()
        })
        .zip(c.m.complex().iter_cells(2))
        .filter(|(row, face)| {
            face.orientation() == 0b011 && row.iter().all(|(e, _)| !c.zeroed.contains(e))
        })
        .map(|(row, _)| row)
        .collect();
    assert!(loops.len() >= 4);
    let rows = |target: fn(usize, f64) -> f64| -> Vec<_> {
        loops
            .iter()
            .enumerate()
            .map(|(i, row)| {
                CutFaceConstraint::new(
                    row.clone(),
                    target(i, row.iter().map(|&(e, w)| w * u.as_slice()[e]).sum()),
                    1.0,
                    CutConstraintKind::Tangential,
                )
            })
            .collect()
    };
    let solve = |field: &CausalTensor<f64>, rows: &[CutFaceConstraint<f64>], options, x0, l0| {
        c.m.leray_project_constrained_weighted_warm(field, &c.zeroed, rows, options, x0, l0)
    };

    let met = rows(|_, circulation| circulation);
    let phi = plain.potential().as_slice();
    assert!(solve(&field, &met, &short, None, None).is_err());
    let (p, _) = solve(&field, &met, &short, Some(phi), None).expect("the potential solves it");
    assert!(distance(p.projected().as_slice(), u.as_slice()) <= 1e-7);

    let exact = tight();
    let turning = rows(|i, _| 0.3 + i as f64);
    let (full, lambda) = solve(u, &turning, &exact, None, None).expect("the solve converges");
    assert!(sup(full.potential().as_slice()) <= 1e-9);
    assert!(solve(u, &turning, &short, None, None).is_err());
    let (p, _) = solve(u, &turning, &short, None, Some(&lambda)).expect("the multipliers solve it");
    assert!(distance(p.projected().as_slice(), full.projected().as_slice()) <= 1e-7);
}

/// A vertex whose edges are all zeroed is outside the system, and what a guess says about it is
/// ignored.
#[test]
fn a_guess_at_an_isolated_vertex_is_ignored() {
    let lattice = Lattice::<2>::open([6, 5]);
    let metric = graded(&lattice);
    let m = manifold(lattice, metric);
    let vertex = 14;
    let boundary = m.complex().boundary_matrix(1);
    let range = boundary.row_indices()[vertex]..boundary.row_indices()[vertex + 1];
    let zeroed = boundary.col_indices()[range].to_vec();
    assert_eq!(zeroed.len(), 4);
    let field = random(m.complex().num_cells(1), 31);
    let cold = m
        .leray_project_constrained_opts(&field, &zeroed, &tight())
        .expect("the solve converges");
    let mut guess = vec![0.0; m.complex().num_cells(0)];
    guess[vertex] = 1e3;
    let warm = m
        .leray_project_constrained_warm_opts(&field, &zeroed, &tight(), Some(&guess))
        .expect("the solve converges");
    assert!(distance(warm.potential().as_slice(), cold.potential().as_slice()) <= 1e-10);
}

/// The gap is the largest difference between the two gradient parts. Both come from the same solve,
/// so they differ in the last bits only, and the gap reproduces that difference exactly.
#[test]
fn gradient_gap_is_the_largest_difference_of_the_two_gradient_parts() {
    let lattice = Lattice::<2>::open([6, 5]);
    let metric = graded(&lattice);
    let m = manifold(lattice, metric);
    let field = random(m.complex().num_cells(1), 31);
    let half = m
        .leray_project_opts(&field, &tight())
        .expect("the solve converges");
    let full = m
        .hodge_decompose_opts(&field, 1, &tight())
        .expect("the solve converges");
    let removed: Vec<f64> = field
        .as_slice()
        .iter()
        .zip(half.projected().as_slice())
        .map(|(w, p)| w - p)
        .collect();
    let want = distance(&removed, full.exact().as_slice());
    assert!(want > 0.0 && want <= 1e-14, "{want}");
    let got = m
        .leray_vs_hodge_gradient_gap(&field, &tight())
        .expect("the solves converge");
    assert_eq!(got, want);
}
