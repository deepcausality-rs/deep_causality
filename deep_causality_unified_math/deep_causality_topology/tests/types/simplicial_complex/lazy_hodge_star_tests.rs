/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for the lazy lumped-mass Hodge ⋆ population.

use deep_causality_num::{BFloat16, lift};
use deep_causality_topology::{Simplex, SimplicialComplex, Skeleton};

#[test]
fn test_lumped_mass_gives_a_vertexless_cell_zero_volume() {
    // A simplex with no vertices spans nothing, so its Cayley-Menger volume is
    // zero. Its lumped-mass dual volume is then zero as well, and a zero is not
    // stored in the sparse diagonal.
    let skeletons = vec![Skeleton::new(0, vec![Simplex::new(vec![])])];
    let complex: SimplicialComplex<f64> =
        SimplicialComplex::with_geometry(skeletons, Vec::new(), Vec::new(), Vec::new(), 2);

    let ops = complex
        .hodge_star_operators()
        .expect("a zero-dimensional complex has no top-volume degeneracy to reject");

    assert_eq!(ops.len(), 1);
    assert_eq!(ops[0].shape(), (1, 1));
    assert!(
        ops[0].values().is_empty(),
        "a cell of zero volume carries no lumped mass"
    );
}

#[test]
fn test_lumped_mass_vertex_dual_volume_is_the_incident_edge_length_halved() {
    // A single edge of length 3 between two vertices. Each endpoint's dual
    // volume is the incident primal volume divided by max_dim + 1 = 2, so both
    // vertex entries are 1.5, and the top-grade entry is 1 / 3.
    let skeletons = vec![
        Skeleton::new(0, vec![Simplex::new(vec![0]), Simplex::new(vec![1])]),
        Skeleton::new(1, vec![Simplex::new(vec![0, 1])]),
    ];
    let coords = vec![0.0, 0.0, 3.0, 0.0];
    let complex: SimplicialComplex<f64> =
        SimplicialComplex::with_geometry(skeletons, Vec::new(), Vec::new(), coords, 2);

    let ops = complex.hodge_star_operators().expect("edge length 3 > 0");

    assert_eq!(ops.len(), 2);
    assert_eq!(ops[0].shape(), (2, 2));
    assert_eq!(ops[0].values(), &[1.5, 1.5]);
    assert_eq!(ops[1].shape(), (1, 1));
    assert!((ops[1].values()[0] - 1.0 / 3.0).abs() < 1e-12);
}

// =============================================================================
// Intermediate-grade masses
//
// The expectations below are closed forms of the lumped Whitney mass,
//     M[sigma] = sum over cells T of   integral over T of  W_sigma . W_sigma  dV,
// evaluated by hand on reference simplices and cross-checked against an independent numpy
// implementation of the same formula.
// =============================================================================

/// The diagonal of a grade's operator, in simplex order, with absent entries read as zero.
fn diagonal(op: &deep_causality_linear::CsrMatrix<f64>) -> Vec<f64> {
    let (rows, _) = op.shape();
    (0..rows)
        .map(|i| {
            let (s, e) = (op.row_indices()[i], op.row_indices()[i + 1]);
            (s..e)
                .find(|&idx| op.col_indices()[idx] == i)
                .map(|idx| op.values()[idx])
                .unwrap_or(0.0)
        })
        .collect()
}

/// The reference triangle (0,0), (1,0), (0,1), scaled by `h`.
fn reference_triangle(h: f64) -> SimplicialComplex<f64> {
    let skeletons = vec![
        Skeleton::new(
            0,
            vec![
                Simplex::new(vec![0]),
                Simplex::new(vec![1]),
                Simplex::new(vec![2]),
            ],
        ),
        Skeleton::new(
            1,
            vec![
                Simplex::new(vec![0, 1]),
                Simplex::new(vec![0, 2]),
                Simplex::new(vec![1, 2]),
            ],
        ),
        Skeleton::new(2, vec![Simplex::new(vec![0, 1, 2])]),
    ];
    let coords = vec![0.0, 0.0, h, 0.0, 0.0, h];
    SimplicialComplex::with_geometry(skeletons, Vec::new(), Vec::new(), coords, 2)
}

/// The reference tetrahedron (0,0,0), (1,0,0), (0,1,0), (0,0,1), scaled by `h`.
fn reference_tetrahedron(h: f64) -> SimplicialComplex<f64> {
    let verts: Vec<Simplex> = (0..4).map(|v| Simplex::new(vec![v])).collect();
    let mut edges = Vec::new();
    let mut faces = Vec::new();
    for i in 0..4 {
        for j in (i + 1)..4 {
            edges.push(Simplex::new(vec![i, j]));
            for k in (j + 1)..4 {
                faces.push(Simplex::new(vec![i, j, k]));
            }
        }
    }
    edges.sort_by_key(|s| s.vertices().to_vec());
    faces.sort_by_key(|s| s.vertices().to_vec());
    let skeletons = vec![
        Skeleton::new(0, verts),
        Skeleton::new(1, edges),
        Skeleton::new(2, faces),
        Skeleton::new(3, vec![Simplex::new(vec![0, 1, 2, 3])]),
    ];
    let coords = vec![0.0, 0.0, 0.0, h, 0.0, 0.0, 0.0, h, 0.0, 0.0, 0.0, h];
    SimplicialComplex::with_geometry(skeletons, Vec::new(), Vec::new(), coords, 3)
}

#[test]
fn test_edge_mass_on_the_reference_triangle_is_the_whitney_mass() {
    // With grad(l0) = (-1,-1), grad(l1) = (1,0), grad(l2) = (0,1) and |T| = 1/2,
    //     M[e_ij] = (2|T| / 12) (|grad l_i|^2 + |grad l_j|^2 - grad l_i . grad l_j)
    // giving 1/3, 1/3 and 1/6 for e01, e02 and e12. The edge lengths, 1, 1 and sqrt(2), are a
    // different quantity and the message below names them so a failure is easy to read.
    let complex = reference_triangle(1.0);
    let ops = complex.hodge_star_operators().unwrap();
    let got = diagonal(&ops[1]);
    let expected = [1.0 / 3.0, 1.0 / 3.0, 1.0 / 6.0];
    for (i, (g, e)) in got.iter().zip(expected.iter()).enumerate() {
        assert!(
            (g - e).abs() < 1e-12,
            "edge {i}: got {g}, expected {e} (the edge length would be {})",
            if i == 2 { 2.0_f64.sqrt() } else { 1.0 }
        );
    }
}

#[test]
fn test_intermediate_masses_on_the_reference_tetrahedron() {
    // |T| = 1/6. Edges of the reference tetrahedron come in two classes: the three meeting the
    // origin and the three opposite it.
    //     k = 1: 1/12 for e01, 1/30 for e12
    //     k = 2: 8/15 for f012, 1/5 for f123
    let complex = reference_tetrahedron(1.0);
    let ops = complex.hodge_star_operators().unwrap();

    let edges = diagonal(&ops[1]);
    // Edge order is lexicographic: 01, 02, 03, 12, 13, 23.
    for (i, e) in [0usize, 1, 2].iter().enumerate() {
        assert!(
            (edges[*e] - 1.0 / 12.0).abs() < 1e-12,
            "edge {i} at the origin: got {}, expected 1/12",
            edges[*e]
        );
    }
    for e in [3usize, 4, 5] {
        assert!(
            (edges[e] - 1.0 / 30.0).abs() < 1e-12,
            "edge {e} opposite the origin: got {}, expected 1/30",
            edges[e]
        );
    }

    // Face order is lexicographic: 012, 013, 023, 123.
    let faces = diagonal(&ops[2]);
    for f in [0usize, 1, 2] {
        assert!(
            (faces[f] - 8.0 / 15.0).abs() < 1e-12,
            "face {f} at the origin: got {}, expected 8/15",
            faces[f]
        );
    }
    assert!(
        (faces[3] - 1.0 / 5.0).abs() < 1e-12,
        "face 123: got {}, expected 1/5",
        faces[3]
    );
}

#[test]
fn test_intermediate_masses_scale_as_h_to_the_n_minus_two_k() {
    // The lumped Whitney mass carries dimension h^(n-2k). Refining the mesh by h must move
    // every grade by exactly that power. The exponent is negative for faces in three dimensions.
    //
    // At k = 1 in three dimensions the exponent is 1, which is also the exponent of an edge
    // length. Only the closed forms above separate the two at that grade.
    let h = 3.0;

    // n = 2: M_1 is dimensionless, so scaling the triangle leaves it unchanged.
    let tri_one = reference_triangle(1.0);
    let tri_h = reference_triangle(h);
    let flat = diagonal(&tri_one.hodge_star_operators().unwrap()[1]);
    let scaled = diagonal(&tri_h.hodge_star_operators().unwrap()[1]);
    for (i, (a, b)) in flat.iter().zip(scaled.iter()).enumerate() {
        assert!(
            (a - b).abs() < 1e-12,
            "2D edge {i}: mass moved from {a} to {b} under scaling; h^(2-2) = 1"
        );
    }

    // n = 3: edges go as h^1, faces as h^-1.
    let tet_one = reference_tetrahedron(1.0);
    let tet_h = reference_tetrahedron(h);
    let one = tet_one.hodge_star_operators().unwrap();
    let big = tet_h.hodge_star_operators().unwrap();

    let (e1, eh) = (diagonal(&one[1]), diagonal(&big[1]));
    for (i, (a, b)) in e1.iter().zip(eh.iter()).enumerate() {
        assert!(
            (a * h - b).abs() < 1e-12,
            "3D edge {i}: expected {} = h * {a}, got {b}",
            a * h
        );
    }

    let (f1, fh) = (diagonal(&one[2]), diagonal(&big[2]));
    for (i, (a, b)) in f1.iter().zip(fh.iter()).enumerate() {
        assert!(
            (a / h - b).abs() < 1e-12,
            "3D face {i}: expected {} = {a} / h, got {b}; the primal area would have scaled as h^2",
            a / h
        );
    }
}

#[test]
fn test_vertex_and_edge_masses_sum_over_every_cell_carrying_the_simplex() {
    // Two triangles sharing edge 12: T1 = (0,0), (1,0), (0,1) and T2 = (1,0), (0,1), (2,2).
    // T2 is not congruent to T1, so the shared edge's two contributions differ, and the edges
    // each carried by a single cell differ from the shared one.
    //     T1: e01 = 1/3, e02 = 1/3, e12 = 1/6
    //     T2: e12 = 7/18, e13 = 2/9, e23 = 2/9
    // from M[e_ij] = (2|T| / 12)(|grad l_i|^2 + |grad l_j|^2 - grad l_i . grad l_j), cross-checked
    // with numpy. Edge 12 carries 1/6 + 7/18 = 5/9. Vertex 1 is the first vertex of edges 12 and
    // 13 and lies on both cells, so for edge 13 one of the cells at its first vertex does not
    // carry it and must contribute nothing.
    //
    // Vertex masses are the incident areas over n + 1 = 3, with |T1| = 1/2 and |T2| = 3/2:
    //     v0 = 1/6, v1 = v2 = 2/3, v3 = 1/2, and v4, on no cell, 0.
    let skeletons = vec![
        Skeleton::new(0, (0..5).map(|v| Simplex::new(vec![v])).collect()),
        Skeleton::new(
            1,
            vec![
                Simplex::new(vec![0, 1]),
                Simplex::new(vec![0, 2]),
                Simplex::new(vec![1, 2]),
                Simplex::new(vec![1, 3]),
                Simplex::new(vec![2, 3]),
            ],
        ),
        Skeleton::new(
            2,
            vec![Simplex::new(vec![0, 1, 2]), Simplex::new(vec![1, 2, 3])],
        ),
    ];
    let coords = vec![0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 2.0, 2.0, 5.0, 5.0];
    let complex: SimplicialComplex<f64> =
        SimplicialComplex::with_geometry(skeletons, Vec::new(), Vec::new(), coords, 2);
    let ops = complex.hodge_star_operators().unwrap();

    let vertices = diagonal(&ops[0]);
    let expected = [1.0 / 6.0, 2.0 / 3.0, 2.0 / 3.0, 1.0 / 2.0, 0.0];
    for (i, (g, e)) in vertices.iter().zip(expected.iter()).enumerate() {
        assert!((g - e).abs() < 1e-12, "vertex {i}: got {g}, expected {e}");
    }

    let edges = diagonal(&ops[1]);
    let expected = [1.0 / 3.0, 1.0 / 3.0, 5.0 / 9.0, 2.0 / 9.0, 2.0 / 9.0];
    for (i, (g, e)) in edges.iter().zip(expected.iter()).enumerate() {
        assert!((g - e).abs() < 1e-12, "edge {i}: got {g}, expected {e}");
    }
}

// =============================================================================
// Irregular cells against quadrature
//
// The masses are integrated directly: the gradients of the barycentric coordinates come from face
// normals, the Whitney forms are evaluated as vectors, and their squares, which are quadratic,
// are integrated by a rule exact for degree two.
// =============================================================================

type V = [f64; 3];

fn sub(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] - b[i])
}

fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// `Σ cᵢ vᵢ`
fn combine(terms: &[(f64, V)]) -> V {
    std::array::from_fn(|i| terms.iter().map(|(c, v)| c * v[i]).sum())
}

/// The mean over a cell of `|W|²` for a function `W` that is linear in the barycentric
/// coordinates. The rule has one node per vertex: `alpha` at that vertex and `beta` elsewhere.
fn mean_square<const N: usize>(alpha: f64, beta: f64, w: impl Fn([f64; N]) -> V) -> f64 {
    (0..N)
        .map(|q| {
            let value = w(std::array::from_fn(|i| if i == q { alpha } else { beta }));
            dot(value, value)
        })
        .sum::<f64>()
        / N as f64
}

/// The Whitney 1-form of the local edge `(i, j)`: `λᵢ ∇λⱼ − λⱼ ∇λᵢ`.
fn edge_form<const N: usize>(l: [f64; N], g: &[V; N], i: usize, j: usize) -> V {
    combine(&[(l[i], g[j]), (-l[j], g[i])])
}

fn assert_masses(op: &deep_causality_linear::CsrMatrix<f64>, expected: &[f64], what: &str) {
    let got = diagonal(op);
    assert_eq!(got.len(), expected.len(), "{what}");
    for (i, (g, e)) in got.iter().zip(expected).enumerate() {
        assert!(
            (g / e - 1.0).abs() < 1e-12,
            "{what} {i}: got {g}, expected {e}"
        );
    }
}

/// The closure of the cells as skeletons, each in lexicographic order.
fn closure(cells: &[Vec<usize>]) -> Vec<Skeleton> {
    let top = cells[0].len();
    (1..=top)
        .map(|size| {
            let faces: std::collections::BTreeSet<Vec<usize>> = cells
                .iter()
                .flat_map(|cell| {
                    (0u32..1 << top)
                        .filter(|mask| mask.count_ones() as usize == size)
                        .map(|mask| {
                            (0..top)
                                .filter(|i| mask >> i & 1 == 1)
                                .map(|i| cell[i])
                                .collect()
                        })
                        .collect::<Vec<_>>()
                })
                .collect();
            Skeleton::new(size - 1, faces.into_iter().map(Simplex::new).collect())
        })
        .collect()
}

/// The sum over the cells containing each simplex of grade `k` of that cell's contribution.
fn assemble(
    skeletons: &[Skeleton],
    k: usize,
    contribution: impl Fn(&[usize], &[usize]) -> f64,
) -> Vec<f64> {
    let cells = skeletons[skeletons.len() - 1].simplices();
    skeletons[k]
        .simplices()
        .iter()
        .map(|sigma| {
            cells
                .iter()
                .filter_map(|cell| {
                    let local: Option<Vec<usize>> = sigma
                        .vertices()
                        .iter()
                        .map(|v| cell.vertices().iter().position(|w| w == v))
                        .collect();
                    local.map(|l| contribution(cell.vertices(), &l))
                })
                .sum()
        })
        .collect()
}

/// Nine points in no special position. The meshes below use some of them, so that a vertex label
/// is not the position of the vertex in the skeleton.
const POINTS: [V; 9] = [
    [90.0, -70.0, 80.0],
    [0.1, 0.2, -0.3],
    [-60.0, 50.0, 95.0],
    [2.0, 0.3, 0.1],
    [0.4, 1.7, 0.2],
    [77.0, 88.0, -66.0],
    [0.5, 0.6, 2.3],
    [-81.0, -93.0, 54.0],
    [1.9, 2.2, 1.8],
];

#[test]
fn test_every_mass_of_a_polyline_in_space() {
    // The squared edge lengths are 1.9² + 0.1² + 0.4² = 3.78 and 1.6² + 1.4² + 0.1² = 4.53. Each
    // edge gives half its length to either end, and its own mass is one over its length.
    let complex: SimplicialComplex<f64> = SimplicialComplex::with_geometry(
        closure(&[vec![1, 3], vec![3, 4]]),
        Vec::new(),
        Vec::new(),
        POINTS.concat(),
        3,
    );
    let ops = complex.hodge_star_operators().expect("two proper edges");
    let (a, b) = (3.78_f64.sqrt(), 4.53_f64.sqrt());
    assert_eq!(ops.len(), 2);
    assert_masses(&ops[0], &[a / 2.0, (a + b) / 2.0, b / 2.0], "vertices");
    assert_masses(&ops[1], &[1.0 / a, 1.0 / b], "edges");
}

#[test]
fn test_every_mass_of_two_irregular_tetrahedra() {
    let skeletons = closure(&[vec![1, 3, 4, 6], vec![3, 4, 6, 8]]);
    let complex: SimplicialComplex<f64> = SimplicialComplex::with_geometry(
        skeletons.clone(),
        Vec::new(),
        Vec::new(),
        POINTS.concat(),
        3,
    );
    let ops = complex.hodge_star_operators().expect("two solid cells");

    let volume = |cell: &[usize]| {
        let p: [V; 4] = std::array::from_fn(|i| POINTS[cell[i]]);
        dot(sub(p[1], p[0]), cross(sub(p[2], p[0]), sub(p[3], p[0]))).abs() / 6.0
    };
    // The gradient of the coordinate at `a` is normal to the opposite face and rises by one from
    // that face to `a`.
    let gradients = |cell: &[usize]| -> [V; 4] {
        let p: [V; 4] = std::array::from_fn(|i| POINTS[cell[i]]);
        std::array::from_fn(|a| {
            let [b, c, d] = [(a + 1) % 4, (a + 2) % 4, (a + 3) % 4];
            let normal = cross(sub(p[c], p[b]), sub(p[d], p[b]));
            combine(&[(1.0 / dot(normal, sub(p[a], p[b])), normal)])
        })
    };
    // The four-node rule of degree two on a tetrahedron.
    let root = 5.0_f64.sqrt();
    let (alpha, beta) = ((5.0 + 3.0 * root) / 20.0, (5.0 - root) / 20.0);

    let vertices = assemble(&skeletons, 0, |cell, _| volume(cell) / 4.0);
    let edges = assemble(&skeletons, 1, |cell, l| {
        let g = gradients(cell);
        volume(cell) * mean_square(alpha, beta, |b: [f64; 4]| edge_form(b, &g, l[0], l[1]))
    });
    let faces = assemble(&skeletons, 2, |cell, l| {
        let g = gradients(cell);
        let (i, j, k) = (l[0], l[1], l[2]);
        volume(cell)
            * mean_square(alpha, beta, |b: [f64; 4]| {
                combine(&[
                    (2.0 * b[i], cross(g[j], g[k])),
                    (2.0 * b[j], cross(g[k], g[i])),
                    (2.0 * b[k], cross(g[i], g[j])),
                ])
            })
    });
    let cells = assemble(&skeletons, 3, |cell, _| 1.0 / volume(cell));

    assert_eq!(ops.len(), 4);
    assert_masses(&ops[0], &vertices, "vertex");
    assert_masses(&ops[1], &edges, "edge");
    assert_masses(&ops[2], &faces, "face");
    assert_masses(&ops[3], &cells, "cell");
}

#[test]
fn test_every_mass_of_a_folded_surface_in_space() {
    // Two triangles in different planes, so the ambient dimension exceeds that of the cells.
    let skeletons = closure(&[vec![1, 3, 4], vec![3, 4, 6]]);
    let complex: SimplicialComplex<f64> = SimplicialComplex::with_geometry(
        skeletons.clone(),
        Vec::new(),
        Vec::new(),
        POINTS.concat(),
        3,
    );
    let ops = complex.hodge_star_operators().expect("two triangles");

    let normal = |cell: &[usize]| {
        let p: [V; 3] = std::array::from_fn(|i| POINTS[cell[i]]);
        cross(sub(p[1], p[0]), sub(p[2], p[0]))
    };
    let area = |cell: &[usize]| dot(normal(cell), normal(cell)).sqrt() / 2.0;
    // In the plane of the triangle, normal to the opposite edge, with height one at `a`.
    let gradients = |cell: &[usize]| -> [V; 3] {
        let n = normal(cell);
        std::array::from_fn(|a| {
            let (b, c) = (cell[(a + 1) % 3], cell[(a + 2) % 3]);
            combine(&[(1.0 / dot(n, n), cross(n, sub(POINTS[c], POINTS[b])))])
        })
    };

    let vertices = assemble(&skeletons, 0, |cell, _| area(cell) / 3.0);
    // The three-node rule of degree two on a triangle.
    let edges = assemble(&skeletons, 1, |cell, l| {
        let g = gradients(cell);
        area(cell)
            * mean_square(2.0 / 3.0, 1.0 / 6.0, |b: [f64; 3]| {
                edge_form(b, &g, l[0], l[1])
            })
    });
    let faces = assemble(&skeletons, 2, |cell, _| 1.0 / area(cell));

    assert_eq!(ops.len(), 3);
    assert_masses(&ops[0], &vertices, "vertex");
    assert_masses(&ops[1], &edges, "edge");
    assert_masses(&ops[2], &faces, "face");
}

/// A cell is degenerate when its volume is at most 100 ε times its longest edge to the power of its
/// dimension.
#[test]
fn test_the_volume_threshold_is_one_hundred_epsilon_of_the_longest_edge() {
    let limit = 100.0 * f64::EPSILON;

    // Right triangle with legs `unit` and `2·h·unit`, of area `h·unit²`, in two and in three
    // dimensions, after a sound triangle. The message names the index of the thin one.
    let triangles = |h: f64, unit: f64, dim: usize| -> SimplicialComplex<f64> {
        let mut coords = vec![0.0; 6 * dim];
        for (vertex, axis, value) in [(1, 0, 1.0), (2, 1, 1.0), (4, 0, 1.0), (5, 1, 2.0 * h)] {
            coords[vertex * dim + axis] = value * unit;
        }
        SimplicialComplex::with_geometry(
            closure(&[vec![0, 1, 2], vec![3, 4, 5]]),
            Vec::new(),
            Vec::new(),
            coords,
            dim,
        )
    };
    for unit in [2.0_f64.powi(-300), 1.0, 1024.0, 2.0_f64.powi(300)] {
        for dim in [2, 3] {
            let msg = triangles(limit, unit, dim)
                .hodge_star_operators()
                .expect_err("a volume at the threshold is rejected")
                .to_string();
            assert!(msg.contains("index 1 has volume"), "{msg}");
        }
        let above = 1.001 * limit;
        let complex = triangles(above, unit, 2);
        let ops = complex.hodge_star_operators().expect("above the threshold");
        let mass = ops[2].get_value_at(1, 1) * unit * unit;
        assert!((mass * above - 1.0).abs() < 1e-12, "unit {unit:e}: {mass}");
    }
}

/// A segment next to one that is longer by many orders of magnitude keeps its own mass. A segment
/// of length zero has none.
#[test]
fn test_a_short_segment_is_not_degenerate() {
    let segments = |h: f64| -> SimplicialComplex<f64> {
        SimplicialComplex::with_geometry(
            closure(&[vec![0, 1], vec![2, 3]]),
            Vec::new(),
            Vec::new(),
            vec![0.0, 1.0, 0.0, h],
            1,
        )
    };
    for h in [1e-3, 1e-15, 1e-100] {
        let complex = segments(h);
        let ops = complex.hodge_star_operators().expect("two segments");
        assert!((ops[1].get_value_at(1, 1) * h - 1.0).abs() < 1e-12, "{h:e}");
    }
    let msg = segments(0.0)
        .hodge_star_operators()
        .expect_err("no length")
        .to_string();
    assert!(msg.contains("index 1 has volume"), "{msg}");
}

#[test]
fn test_an_isolated_point_has_unit_mass() {
    // At dimension zero the volume of a point is one and it is its own star.
    let complex: SimplicialComplex<f64> = SimplicialComplex::with_geometry(
        closure(&[vec![2], vec![5]]),
        Vec::new(),
        Vec::new(),
        vec![0.0; 12],
        2,
    );
    let ops = complex.hodge_star_operators().expect("two points");
    assert_eq!(ops.len(), 1);
    assert_eq!(diagonal(&ops[0]), [1.0, 1.0]);
}

/// Cells whose sizes differ by more than the range of the scalar each have their own masses.
#[test]
fn test_cells_of_very_different_size_keep_their_masses() {
    let (small, large) = (1e-300, 1e300);
    let complex: SimplicialComplex<f64> = SimplicialComplex::with_geometry(
        closure(&[vec![0, 1], vec![1, 2]]),
        Vec::new(),
        Vec::new(),
        vec![small, 0.0, large],
        1,
    );
    let ops = complex.hodge_star_operators().expect("two segments");
    assert_masses(&ops[0], &[small / 2.0, large / 2.0, large / 2.0], "vertex");
    assert_masses(&ops[1], &[1.0 / small, 1.0 / large], "edge");

    // Two copies of the reference triangle that share their corner at the origin. The edge masses
    // of a triangle do not depend on its size.
    let (small, large) = (2.0_f64.powi(-500), 2.0_f64.powi(500));
    let complex: SimplicialComplex<f64> = SimplicialComplex::with_geometry(
        closure(&[vec![0, 1, 2], vec![0, 3, 4]]),
        Vec::new(),
        Vec::new(),
        vec![0.0, 0.0, small, 0.0, 0.0, small, large, 0.0, 0.0, large],
        2,
    );
    let ops = complex.hodge_star_operators().expect("two triangles");
    let vertex = |h: f64| h * h / 6.0;
    let (s, l) = (vertex(small), vertex(large));
    assert_masses(&ops[0], &[s + l, s, s, l, l], "vertex");
    let (leg, hypotenuse) = (1.0 / 3.0, 1.0 / 6.0);
    // Edge order: 01, 02, 03, 04, 12, 34.
    let edges = [leg, leg, leg, leg, hypotenuse, hypotenuse];
    assert_masses(&ops[1], &edges, "edge");
    let faces = [2.0 / small / small, 2.0 / large / large];
    assert_masses(&ops[2], &faces, "face");
}

/// The masses do not depend on where a cell lies. The offset is `2²²` times the size of the cell,
/// whose coordinates are exact.
#[test]
fn test_masses_do_not_depend_on_the_distance_from_the_origin() {
    let size = 2.0_f32.powi(-8);
    let build = |offset: f32| -> SimplicialComplex<f32> {
        let coords = (0..5)
            .flat_map(|v| (0..4).map(move |axis| if v == axis + 1 { size } else { 0.0 }))
            .map(|x| x + offset)
            .collect();
        SimplicialComplex::with_geometry(
            closure(&[vec![0, 1, 2, 3, 4]]),
            Vec::new(),
            Vec::new(),
            coords,
            4,
        )
    };
    let (near, far) = (build(0.0), build(2.0_f32.powi(14)));
    assert_eq!(
        far.hodge_star_operators().expect("a regular corner"),
        near.hodge_star_operators().expect("a regular corner")
    );
}

/// Tilting space into a fourth dimension is an isometry, so a tetrahedron keeps its masses.
#[test]
fn test_every_mass_of_a_tetrahedron_in_four_dimensions() {
    let build = |coords: Vec<f64>, dim: usize| -> SimplicialComplex<f64> {
        SimplicialComplex::with_geometry(
            closure(&[vec![1, 3, 4, 6]]),
            Vec::new(),
            Vec::new(),
            coords,
            dim,
        )
    };
    let flat = build(POINTS.concat(), 3);
    let tilted = POINTS
        .iter()
        .flat_map(|&[x, y, z]| [x, 0.6 * y, 0.8 * y, z])
        .collect();
    let tilted = build(tilted, 4);
    let want = flat.hodge_star_operators().expect("a solid cell");
    let got = tilted.hodge_star_operators().expect("a solid cell");
    assert_eq!(got.len(), 4);
    for (k, (got, want)) in got.iter().zip(want).enumerate() {
        assert_masses(got, &diagonal(want), &format!("grade {k}, simplex"));
    }
}

/// For `BFloat16` the threshold is `√ε / n!`, here `0.0442`, times the longest edge squared.
#[test]
fn test_the_volume_threshold_of_a_scalar_of_few_digits() {
    for (area, sound) in [(0.03, false), (0.06, true)] {
        let coords = [0.0, 0.0, 1.0, 0.0, 0.0, 2.0 * area];
        let complex: SimplicialComplex<BFloat16> = SimplicialComplex::with_geometry(
            closure(&[vec![0, 1, 2]]),
            Vec::new(),
            Vec::new(),
            coords.map(lift::<BFloat16>).to_vec(),
            2,
        );
        assert_eq!(complex.hodge_star_operators().is_ok(), sound, "area {area}");
    }
}
