/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Laws of the discrete exterior calculus on cubical lattices: nilpotency, adjointness of `d` and
//! `δ` under the mass inner product, the plane-wave spectrum of the Hodge Laplacian at every
//! grade, the finite-volume form of `δ` on a graded mesh, and covariance under a uniform scaling
//! of all lengths. Every metric is non-unit and anisotropic.

use deep_causality_num::{Float, Float106};
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    CellClass, ChainComplex, CubicalReggeGeometry, CutCellRegistry, DecStencilTables,
    LatticeComplex, Manifold, Primitive,
};

type Lattice<const D: usize> = LatticeComplex<D, f64>;

fn manifold<const D: usize>(
    lattice: Lattice<D>,
    metric: CubicalReggeGeometry<D, f64>,
) -> Manifold<Lattice<D>, f64> {
    let total: usize = (0..=D).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).expect("lengths agree");
    Manifold::from_cubical_with_metric(lattice, data, metric, 0)
}

/// Integers in `[-9, 9]`, so sums of a few of them are exact in `f64`.
fn integer_cochain(len: usize, seed: u64) -> Vec<f64> {
    let mut state = seed;
    (0..len)
        .map(|_| {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((state >> 33) % 19) as f64 - 9.0
        })
        .collect()
}

/// Distinct per-edge lengths in `[0.5, 1.5)`.
fn edge_lengths(count: usize) -> Vec<f64> {
    (0..count)
        .map(|i| 0.5 + ((i * 37 + 11) % 101) as f64 / 101.0)
        .collect()
}

fn dot(a: &[f64], b: &[f64]) -> f64 {
    assert_eq!(a.len(), b.len());
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn dot_abs(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| (x * y).abs()).sum()
}

fn assert_nilpotent_and_adjoint<const D: usize>(m: &Manifold<Lattice<D>, f64>, what: &str) {
    for k in 0..D {
        let alpha = integer_cochain(m.complex().num_cells(k), 11 + k as u64);
        let beta = integer_cochain(m.complex().num_cells(k + 1), 29 + k as u64);

        let d_alpha = m.exterior_derivative_of(&alpha, k);
        assert!(
            d_alpha.as_slice().iter().any(|&x| x != 0.0),
            "{what}: d_{k} α"
        );
        let dd = m.exterior_derivative_of(d_alpha.as_slice(), k + 1);
        assert!(dd.as_slice().iter().all(|&x| x == 0.0), "{what}: d d_{k}");

        // ⟨dα, β⟩ under M_{k+1} equals ⟨α, δβ⟩ under M_k.
        let star_beta = m.hodge_star_of(&beta, k + 1);
        let delta_beta = m.codifferential_of(&beta, k + 1);
        let star_delta_beta = m.hodge_star_of(delta_beta.as_slice(), k);
        let lhs = dot(d_alpha.as_slice(), star_beta.as_slice());
        let rhs = dot(&alpha, star_delta_beta.as_slice());
        let scale = dot_abs(d_alpha.as_slice(), star_beta.as_slice());
        assert!(
            (lhs - rhs).abs() <= 1e-13 * scale,
            "{what}: grade {k}: ⟨dα, β⟩ = {lhs}, ⟨α, δβ⟩ = {rhs}"
        );

        if k > 0 {
            let dd = m.codifferential_of(delta_beta.as_slice(), k);
            let size = delta_beta
                .as_slice()
                .iter()
                .fold(0.0_f64, |a, x| a.max(x.abs()));
            // The largest entry of `δ` is below 40 for lengths of at least 0.5.
            for &x in dd.as_slice() {
                assert!(x.abs() <= 1e-12 * size, "{what}: δδ at grade {k}: {x}");
            }
        }
    }
}

#[test]
fn d_and_delta_are_nilpotent_and_adjoint_on_anisotropic_and_graded_metrics() {
    let two = [
        Lattice::<2>::new([4, 5], [true, true]),
        Lattice::<2>::new([4, 3], [false, false]),
        Lattice::<2>::new([5, 4], [true, false]),
    ];
    for lattice in two {
        let n1 = lattice.num_cells(1);
        let axis = CubicalReggeGeometry::per_axis([0.7, 1.9]);
        assert_nilpotent_and_adjoint(&manifold(lattice.clone(), axis), "2D per-axis");
        let edges = CubicalReggeGeometry::from_edge_lengths(edge_lengths(n1));
        assert_nilpotent_and_adjoint(&manifold(lattice, edges), "2D per-edge");
    }
    let three = [
        Lattice::<3>::new([3, 4, 5], [true, true, true]),
        Lattice::<3>::new([3, 4, 3], [false, true, false]),
    ];
    for lattice in three {
        let n1 = lattice.num_cells(1);
        let axis = CubicalReggeGeometry::per_axis([0.7, 1.9, 1.3]);
        assert_nilpotent_and_adjoint(&manifold(lattice.clone(), axis), "3D per-axis");
        let edges = CubicalReggeGeometry::from_edge_lengths(edge_lengths(n1));
        assert_nilpotent_and_adjoint(&manifold(lattice, edges), "3D per-edge");
    }
}

/// On a flat torus every component of a `k`-form with one wave vector is an eigenvector of `Δ_k`
/// with eigenvalue `Σ_d (2 − 2·cos θ_d) / h_d²`, whatever the grade.
fn assert_plane_wave_spectrum<const D: usize>(
    shape: [usize; D],
    lengths: [f64; D],
    modes: [usize; D],
) {
    let m = manifold(
        Lattice::<D>::torus(shape),
        CubicalReggeGeometry::per_axis(lengths),
    );
    let theta: Vec<f64> = (0..D)
        .map(|d| core::f64::consts::TAU * modes[d] as f64 / shape[d] as f64)
        .collect();
    let eigenvalue: f64 = (0..D)
        .map(|d| (2.0 - 2.0 * theta[d].cos()) / (lengths[d] * lengths[d]))
        .sum();
    for k in 0..=D {
        let form: Vec<f64> = m
            .complex()
            .iter_cells(k)
            .map(|c| {
                let phase: f64 = (0..D).map(|d| theta[d] * c.position()[d] as f64).sum();
                // One amplitude and phase shift per orientation.
                let o = f64::from(c.orientation());
                (1.0 + o) * (phase + 0.3 * o).cos()
            })
            .collect();
        let lap = m.laplacian_of(&form, k);
        assert_eq!(lap.len(), form.len());
        for (i, (l, f)) in lap.as_slice().iter().zip(&form).enumerate() {
            assert!(
                (l - eigenvalue * f).abs() <= 1e-12 * eigenvalue * (1 << D) as f64,
                "grade {k}, cell {i}: Δα = {l}, λα = {}",
                eigenvalue * f
            );
        }
    }
}

#[test]
fn laplacian_has_the_plane_wave_spectrum_at_every_grade() {
    assert_plane_wave_spectrum([5, 7], [0.5, 1.7], [1, 2]);
    assert_plane_wave_spectrum([8, 3], [2.0, 0.3], [3, 1]);
    assert_plane_wave_spectrum([4, 5, 6], [0.5, 1.7, 0.9], [1, 2, 1]);
}

/// On a box, `Π_d cos(π·m_d·j_d / (N_d − 1))` is an eigenvector of `Δ₀` with the halved boundary
/// masses.
#[test]
fn laplacian_of_a_neumann_mode_on_a_box_is_its_eigenvalue_times_the_mode() {
    let shape = [5usize, 7];
    let lengths = [0.6, 1.4];
    let modes = [2.0, 3.0];
    let m = manifold(
        Lattice::<2>::open(shape),
        CubicalReggeGeometry::per_axis(lengths),
    );
    let theta = [
        core::f64::consts::PI * modes[0] / 4.0,
        core::f64::consts::PI * modes[1] / 6.0,
    ];
    let eigenvalue: f64 = (0..2)
        .map(|d| (2.0 - 2.0 * theta[d].cos()) / (lengths[d] * lengths[d]))
        .sum();
    let mode: Vec<f64> = m
        .complex()
        .iter_cells(0)
        .map(|c| {
            let p = c.position();
            (theta[0] * p[0] as f64).cos() * (theta[1] * p[1] as f64).cos()
        })
        .collect();
    let lap = m.laplacian_of(&mode, 0);
    for (l, f) in lap.as_slice().iter().zip(&mode) {
        assert!((l - eigenvalue * f).abs() <= 1e-13 * eigenvalue);
    }
}

/// On a mesh graded along both axes, `(δu)_p = −Σ_d (v⁺ − v⁻) / ĥ_d`, where `v = u / h` is the
/// velocity on an edge and `ĥ` the distance between the midpoints of the two edges.
#[test]
fn codifferential_on_a_graded_mesh_is_the_finite_volume_divergence() {
    let hx = [0.5, 0.8, 1.3, 0.9];
    let hy = [1.1, 0.4, 0.7];
    let lattice = Lattice::<2>::torus([4, 3]);
    let lengths: Vec<f64> = lattice
        .iter_cells(1)
        .map(|c| match c.orientation() {
            0b01 => hx[c.position()[0]],
            _ => hy[c.position()[1]],
        })
        .collect();
    let velocity = integer_cochain(lattice.num_cells(1), 5);
    let u: Vec<f64> = velocity.iter().zip(&lengths).map(|(v, h)| v * h).collect();
    let m = manifold(lattice, CubicalReggeGeometry::from_edge_lengths(lengths));
    let delta = m.codifferential_of(&u, 1);
    // Edges are ordered axis 0 first, each block with axis 0 fastest.
    let vx = |i: usize, j: usize| velocity[i % 4 + 4 * (j % 3)];
    let vy = |i: usize, j: usize| velocity[12 + i % 4 + 4 * (j % 3)];
    for j in 0..3 {
        for i in 0..4 {
            let dx = (vx(i, j) - vx(i + 3, j)) / (0.5 * (hx[i] + hx[(i + 3) % 4]));
            let dy = (vy(i, j) - vy(i, j + 2)) / (0.5 * (hy[j] + hy[(j + 2) % 3]));
            let got = delta.as_slice()[i + 4 * j];
            assert!(
                (got + dx + dy).abs() <= 1e-12,
                "vertex ({i}, {j}): δu = {got}, −div v = {}",
                -(dx + dy)
            );
        }
    }
}

/// Scaling every length by `s` multiplies `δ` by `s⁻²`. For `s` a power of two the scaling is
/// exact in `f64`, down to vertex masses near `1e-27`.
#[test]
fn codifferential_scales_with_the_inverse_square_of_the_lengths() {
    let base = [0.75, 1.25, 1.5];
    let unscaled = manifold(
        Lattice::<3>::new([3, 4, 3], [true, false, true]),
        CubicalReggeGeometry::per_axis(base),
    );
    for exponent in [-30, -14, -7, 20] {
        let s = 2.0_f64.powi(exponent);
        let scaled = manifold(
            Lattice::<3>::new([3, 4, 3], [true, false, true]),
            CubicalReggeGeometry::per_axis(base.map(|l| l * s)),
        );
        let tables = DecStencilTables::compile(&scaled).expect("metric attached");
        for k in 1..=3 {
            let form = integer_cochain(scaled.complex().num_cells(k), 40 + k as u64);
            let expected: Vec<f64> = unscaled
                .codifferential_of(&form, k)
                .as_slice()
                .iter()
                .map(|x| x / (s * s))
                .collect();
            let close = |got: &[f64]| {
                got.len() == expected.len()
                    && got
                        .iter()
                        .zip(&expected)
                        .all(|(g, e)| (g - e).abs() <= 1e-13 / (s * s) * 50.0)
            };
            let got = scaled.codifferential_of(&form, k);
            assert!(close(got.as_slice()), "δ_{k} at scale 2^{exponent}");
            let mut out = vec![0.0; expected.len()];
            match k {
                1 => tables.apply_delta1(&form, &mut out).expect("lengths agree"),
                2 => tables.apply_delta2(&form, &mut out).expect("lengths agree"),
                _ => continue,
            }
            assert!(close(&out), "compiled δ_{k} at scale 2^{exponent}");
        }
    }
}

#[test]
fn codifferential_keeps_the_precision_of_float106() {
    let third = Float106::from(1.0) / Float106::from(3.0);
    let lattice = LatticeComplex::<2, Float106>::torus([3, 4]);
    let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();
    let zero = Float106::from(0.0);
    let data = CausalTensor::new(vec![zero; total], vec![total]).expect("lengths agree");
    let m = Manifold::from_cubical_with_metric(
        lattice,
        data,
        CubicalReggeGeometry::per_axis([third, Float106::from(1.0)]),
        0,
    );
    // One unit on the x-edge leaving the origin: δu is −9 at its tail and +9 at its head.
    let mut u = vec![zero; m.complex().num_cells(1)];
    u[0] = Float106::from(1.0);
    let delta = m.codifferential_of(&u, 1);
    let tol = Float106::from(1e-29);
    assert!((delta.as_slice()[0] + Float106::from(9.0)).abs() < tol);
    assert!((delta.as_slice()[1] - Float106::from(9.0)).abs() < tol);
    assert!(delta.as_slice()[2..].iter().all(|&x| x == zero));
}

// ---------------------------------------------------------------------------
// de Rham and sharp maps
// ---------------------------------------------------------------------------

/// Vertex coordinates along each axis of a box graded in every direction.
const NODES: [&[f64]; 3] = [
    &[0.0, 0.5, 1.25, 1.5, 2.5],
    &[-1.0, 0.25, 0.5, 1.5],
    &[2.0, 2.25, 3.5],
];

fn graded_box() -> Manifold<Lattice<3>, f64> {
    let lattice = Lattice::<3>::open([5, 4, 3]);
    let lengths = lattice
        .iter_cells(1)
        .map(|c| {
            let axis = c.orientation().trailing_zeros() as usize;
            let i = c.position()[axis];
            NODES[axis][i + 1] - NODES[axis][i]
        })
        .collect();
    manifold(lattice, CubicalReggeGeometry::from_edge_lengths(lengths))
}

fn coordinates(m: &Manifold<Lattice<3>, f64>) -> Vec<[f64; 3]> {
    m.complex()
        .iter_cells(0)
        .map(|c| core::array::from_fn(|a| NODES[a][c.position()[a]]))
        .collect()
}

/// The trapezoid rule is exact on the linear field `∇f` of a quadratic `f`, so `♭(∇f) = df`.
#[test]
fn de_rham_of_the_gradient_of_a_quadratic_is_its_exterior_derivative() {
    let m = graded_box();
    let points = coordinates(&m);
    let f: Vec<f64> = points
        .iter()
        .map(|[x, y, z]| x * x - 3.0 * y * y + 0.5 * z * z + 2.0 * x * y - y * z + 4.0 * x)
        .collect();
    let gradient: Vec<f64> = points
        .iter()
        .flat_map(|[x, y, z]| [2.0 * x + 2.0 * y + 4.0, -6.0 * y + 2.0 * x - z, z - y])
        .collect();
    let len = gradient.len();
    let gradient = CausalTensor::new(gradient, vec![len]).expect("lengths agree");
    let flat = m.de_rham(&gradient).expect("metric attached");
    let df = m.exterior_derivative_of(&f, 0);
    assert_eq!(flat.len(), df.len());
    for (e, (a, b)) in flat.as_slice().iter().zip(df.as_slice()).enumerate() {
        assert!((a - b).abs() <= 1e-13, "edge {e}: {a} vs {b}");
    }
}

/// The slope of `x²` over the edge `[a, b]` is `a + b`, so `♯(d(x²))` at a vertex is the mean of
/// that sum over the incident edges, and the single edge's value on the boundary.
#[test]
fn sharp_averages_the_slopes_of_the_incident_edges() {
    let m = graded_box();
    let weights = [1.0, -2.0, 3.0];
    let f: Vec<f64> = coordinates(&m)
        .iter()
        .map(|p| (0..3).map(|a| weights[a] * p[a] * p[a]).sum())
        .collect();
    let df = m.exterior_derivative_of(&f, 0);
    let sharp = m.sharp(&df).expect("metric attached");
    for (v, c) in m.complex().iter_cells(0).enumerate() {
        for axis in 0..3 {
            let (nodes, i) = (NODES[axis], c.position()[axis]);
            let mut slopes = Vec::new();
            if i > 0 {
                slopes.push(nodes[i - 1] + nodes[i]);
            }
            if i + 1 < nodes.len() {
                slopes.push(nodes[i] + nodes[i + 1]);
            }
            let expected = weights[axis] * slopes.iter().sum::<f64>() / slopes.len() as f64;
            let got = sharp.as_slice()[3 * v + axis];
            assert!(
                (got - expected).abs() <= 1e-12,
                "vertex {v}, axis {axis}: {got}"
            );
        }
    }
}

#[test]
fn sharp_inverts_de_rham_on_constant_fields_of_a_graded_torus() {
    let lattice = Lattice::<2>::torus([4, 3]);
    let lengths = edge_lengths(lattice.num_cells(1));
    let m = manifold(lattice, CubicalReggeGeometry::from_edge_lengths(lengths));
    let field = CausalTensor::new([1.5, -0.7].repeat(12), vec![24]).expect("lengths agree");
    let flat = m.de_rham(&field).expect("metric attached");
    let back = m.sharp(&flat).expect("metric attached");
    for (a, b) in back.as_slice().iter().zip(field.as_slice()) {
        assert!((a - b).abs() <= 1e-15);
    }
}

/// A vertex whose dual cell is `1e-14` of the largest one counts as massless and gets zero, and
/// one at `1e-10` gets its value, from the operator and from the compiled tables alike.
#[test]
fn codifferential_drops_vertices_of_negligible_mass_only() {
    for (short, kept) in [(1e-7, false), (1e-5, true)] {
        let lattice = Lattice::<2>::open([5, 4]);
        let lengths = lattice
            .iter_cells(1)
            .map(|c| if *c.position() == [0, 0] { short } else { 1.0 })
            .collect();
        let m = manifold(lattice, CubicalReggeGeometry::from_edge_lengths(lengths));
        let u = vec![1.0; m.complex().num_cells(1)];
        let generic = m.codifferential_of(&u, 1);
        let tables = DecStencilTables::compile(&m).expect("metric attached");
        let mut compiled = vec![f64::NAN; m.complex().num_cells(0)];
        tables
            .apply_delta1(&u, &mut compiled)
            .expect("lengths agree");
        for value in [generic.as_slice()[0], compiled[0]] {
            assert_eq!(value != 0.0, kept, "short edges {short}: {value}");
        }
    }
}

/// On a grid of femtometre cells the vertex masses `h³` are subnormal in `f32`, so their
/// reciprocals overflow, while the quotient of the masses `h / h³` does not. The divergence of a
/// field that points out of the corner is `3 · 2 / h²`, from the operator and from the tables.
#[test]
fn codifferential_divides_by_masses_whose_reciprocal_overflows() {
    let h = 1.2e-13f32;
    let lattice = LatticeComplex::<3, f32>::open([3, 3, 3]);
    let total = (0..=3).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).expect("lengths agree");
    let m = Manifold::from_cubical_with_metric(
        lattice,
        data,
        CubicalReggeGeometry::per_axis([h; 3]),
        0,
    );
    let u = vec![1.0f32; m.complex().num_cells(1)];
    let tables = DecStencilTables::compile(&m).expect("metric attached");
    let mut compiled = vec![f32::NAN; m.complex().num_cells(0)];
    tables
        .apply_delta1(&u, &mut compiled)
        .expect("lengths agree");
    let expected = -6.0 / (f64::from(h) * f64::from(h));
    for value in [m.codifferential_of(&u, 1).as_slice()[0], compiled[0]] {
        let relative = (f64::from(value) - expected).abs() / expected.abs();
        assert!(relative < 1e-5, "{value} against {expected}");
    }
}

// ---------------------------------------------------------------------------
// Interior product
// ---------------------------------------------------------------------------

/// Contracts the constant `X` with a constant `k`-form of independent components and compares each
/// cell with `(i_X ω)_J = Σ_{i ∉ J} (−1)^{#{j ∈ J : j < i}} X_i ω_{J ∪ i}`, integrated over the
/// cell, up to and including the walls, and up to `body`. A cell whose dual is dry is skipped.
fn assert_constant_contraction_around<const D: usize>(
    shape: [usize; D],
    periodic: [bool; D],
    lengths: [f64; D],
    body: CutCellRegistry<D, f64>,
) {
    let m = manifold(
        Lattice::<D>::new(shape, periodic),
        CubicalReggeGeometry::per_axis(lengths).with_cut_cells(body.clone()),
    );
    let metric = CubicalReggeGeometry::per_axis(lengths);
    let measure = |mask: u32| -> f64 {
        (0..D)
            .filter(|a| mask & (1 << a) != 0)
            .map(|a| lengths[a])
            .product()
    };
    let component = |mask: u32| 1.0 + f64::from(mask * mask) * 0.7;
    let x: [f64; D] = core::array::from_fn(|a| [1.3, -0.4, 2.2][a]);
    let x_flat: Vec<f64> = m
        .complex()
        .iter_cells(1)
        .map(|c| {
            let a = c.orientation().trailing_zeros() as usize;
            x[a] * lengths[a]
        })
        .collect();
    let len = x_flat.len();
    let x_flat = CausalTensor::new(x_flat, vec![len]).expect("lengths agree");

    for k in 1..=D {
        let omega: Vec<f64> = m
            .complex()
            .iter_cells(k)
            .map(|c| component(c.orientation()) * measure(c.orientation()))
            .collect();
        let len = omega.len();
        let omega = CausalTensor::new(omega, vec![len]).expect("lengths agree");
        let got = m
            .interior_product(&x_flat, &omega, k)
            .expect("grades and lengths agree");
        let mut wet = 0;
        for (cell, value) in m.complex().iter_cells(k - 1).zip(got.as_slice()) {
            if body.dual_fluid_fraction(&metric, m.complex(), &cell) == 0.0 {
                continue;
            }
            wet += 1;
            let j = cell.orientation();
            let expected: f64 = (0..D)
                .filter(|i| j & (1 << i) == 0)
                .map(|i| {
                    let before = (j & ((1 << i) - 1)).count_ones();
                    let sign = if before % 2 == 0 { 1.0 } else { -1.0 };
                    sign * x[i] * component(j | (1 << i))
                })
                .sum::<f64>()
                * measure(j);
            assert!(
                (value - expected).abs() <= 1e-12 * (1.0 + expected.abs()),
                "D={D}, k={k}, J={j:b}: {value} vs {expected}"
            );
        }
        assert!(wet > 0, "D={D}, k={k}: every dual cell is dry");
    }
}

fn assert_constant_contraction<const D: usize>(
    shape: [usize; D],
    periodic: [bool; D],
    lengths: [f64; D],
) {
    assert_constant_contraction_around(shape, periodic, lengths, CutCellRegistry::new());
}

/// The body in a lattice of the given spacings. It holds cut and solid cells.
fn cut_by<const D: usize>(
    shape: [usize; D],
    periodic: [bool; D],
    lengths: [f64; D],
    body: Primitive<D, f64>,
) -> CutCellRegistry<D, f64> {
    let lattice = Lattice::<D>::new(shape, periodic);
    let metric = CubicalReggeGeometry::per_axis(lengths);
    let registry = CutCellRegistry::from_primitive(&lattice, &metric, &body).expect("supported");
    for class in [CellClass::Cut, CellClass::Solid] {
        assert!(registry.iter().any(|(_, cell)| cell.class() == class));
    }
    registry
}

#[test]
fn interior_product_of_constant_fields_is_exact_up_to_an_immersed_body() {
    let (shape, lengths) = ([9, 8], [0.7, 0.9]);
    for periodic in [[true, true], [false, false]] {
        for body in [
            Primitive::ball([3.1, 3.4], 1.7),
            // Reaches the wall of the open lattice and the seam of the torus.
            Primitive::ball([0.4, 3.4], 1.9),
        ] {
            let registry = cut_by(shape, periodic, lengths, body);
            // The floor of merged cells is a part of the star.
            for registry in [registry.clone(), registry.with_cell_merging(0.25)] {
                assert_constant_contraction_around(shape, periodic, lengths, registry);
            }
        }
    }
    let (shape, periodic, lengths) = ([6, 4, 6], [false, true, false], [0.7, 1.9, 0.8]);
    for body in [
        Primitive::cylinder(1, [1.8, 0.0, 2.1], 1.3),
        Primitive::halfspace([1.0, 0.3, 0.5], 1.9),
    ] {
        let registry = cut_by(shape, periodic, lengths, body);
        assert_constant_contraction_around(shape, periodic, lengths, registry);
    }
}

#[test]
fn interior_product_of_constant_fields_is_the_algebraic_contraction() {
    assert_constant_contraction([4, 5], [true, true], [0.7, 1.9]);
    assert_constant_contraction([6, 7], [false, false], [0.7, 1.9]);
    assert_constant_contraction([4, 3], [false, false], [0.7, 1.9]);
    assert_constant_contraction([3, 4, 5], [true, true, true], [0.7, 1.9, 1.3]);
    assert_constant_contraction([6, 3, 6], [false, true, false], [0.7, 1.9, 1.3]);
    assert_constant_contraction([4, 3, 2], [false, true, false], [0.7, 1.9, 1.3]);
}
