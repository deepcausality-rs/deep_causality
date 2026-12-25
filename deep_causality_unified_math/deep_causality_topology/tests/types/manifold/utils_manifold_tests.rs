/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Degenerate-shape branches of the manifold validation helpers behind
//! `ManifoldTopology` (`is_oriented`, `satisfies_link_condition`,
//! `has_boundary`): a complex with no simplices above dimension 0, a complex
//! whose boundary operator was never supplied, a link-condition rejection at
//! construction, and a closed surface.

use deep_causality_linear::CsrMatrix;
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    BaseTopology, ChainComplex, Manifold, ManifoldTopology, Simplex, SimplicialComplex,
    SimplicialComplexBuilder, Skeleton, TopologyError, TopologyErrorEnum,
};

fn vertices(n: usize) -> Skeleton {
    Skeleton::new(0, (0..n).map(|i| Simplex::new(vec![i])).collect())
}

fn zeros(n: usize) -> CausalTensor<f64> {
    CausalTensor::new(vec![0.0; n], vec![n]).unwrap()
}

/// A complex of isolated points is a 0-manifold: it is oriented, it satisfies
/// the link condition vacuously, and it has no boundary.
#[test]
fn point_cloud_complex_is_a_zero_dimensional_manifold_without_boundary() {
    let complex: SimplicialComplex<f64> =
        SimplicialComplex::new(vec![vertices(3)], vec![], vec![], vec![]);
    let m = Manifold::new(complex, zeros(3), 0).expect("three isolated points form a 0-manifold");

    assert!(m.is_oriented(), "points carry no orientation to violate");
    assert!(m.satisfies_link_condition());
    assert!(
        !m.has_boundary(),
        "a 0-manifold has no codimension-1 faces, so no boundary"
    );
    assert_eq!(m.euler_characteristic(), 3);
}

/// With no boundary operator supplied the top-grade incidence matrix is empty,
/// so the orientation test has no row sum to reject and the boundary test has no
/// row to find a single coface in. Both answer from the empty matrix instead of
/// indexing into it.
#[test]
fn complex_without_boundary_operators_reads_as_oriented_and_boundaryless() {
    // Two vertices and one edge, but the 1-skeleton's incidence matrix is absent.
    let edges = Skeleton::new(1, vec![Simplex::new(vec![0, 1])]);
    let complex: SimplicialComplex<f64> =
        SimplicialComplex::new(vec![vertices(2), edges], vec![], vec![], vec![]);
    let m = Manifold::new(complex, zeros(3), 0).expect("segment passes both manifold checks");

    assert!(m.is_oriented());
    assert!(!m.has_boundary());
}

/// The link condition rejects a vertex whose link is neither a sphere nor a
/// disk. In a 1-complex the link of a vertex is its incident-edge count, which
/// must be 2 (sphere) or 1 (disk); a degree-3 hub is neither, so the manifold
/// constructor refuses the complex.
#[test]
fn degree_three_hub_fails_the_link_condition() {
    let edges = Skeleton::new(
        1,
        vec![
            Simplex::new(vec![0, 1]),
            Simplex::new(vec![0, 2]),
            Simplex::new(vec![0, 3]),
        ],
    );
    let complex: SimplicialComplex<f64> =
        SimplicialComplex::new(vec![vertices(4), edges], vec![], vec![], vec![]);

    let err = Manifold::new(complex, zeros(7), 0).expect_err("a degree-3 hub is not a 1-manifold");
    match err.0 {
        TopologyErrorEnum::ManifoldError(msg) => {
            assert!(
                msg.contains("manifold properties"),
                "unexpected message: {msg}"
            );
        }
        other => panic!("expected ManifoldError, got {other:?}"),
    }
}

/// The boundary of a tetrahedron is a closed surface: every edge is shared by
/// exactly two triangles, so no edge is a boundary face and `has_boundary` walks
/// the whole incidence matrix before answering `false`.
#[test]
fn closed_surface_has_no_boundary() {
    // Vertices 0..3; edges [01],[02],[03],[12],[13],[23]; faces [012],[013],[023],[123].
    let edges = Skeleton::new(
        1,
        vec![
            Simplex::new(vec![0, 1]),
            Simplex::new(vec![0, 2]),
            Simplex::new(vec![0, 3]),
            Simplex::new(vec![1, 2]),
            Simplex::new(vec![1, 3]),
            Simplex::new(vec![2, 3]),
        ],
    );
    let faces = Skeleton::new(
        2,
        vec![
            Simplex::new(vec![0, 1, 2]),
            Simplex::new(vec![0, 1, 3]),
            Simplex::new(vec![0, 2, 3]),
            Simplex::new(vec![1, 2, 3]),
        ],
    );

    // d1: 4 vertices x 6 edges, standard endpoint incidence.
    let d1 = CsrMatrix::from_triplets(
        4,
        6,
        &[
            (0, 0, -1i8),
            (1, 0, 1),
            (0, 1, -1),
            (2, 1, 1),
            (0, 2, -1),
            (3, 2, 1),
            (1, 3, -1),
            (2, 3, 1),
            (1, 4, -1),
            (3, 4, 1),
            (2, 5, -1),
            (3, 5, 1),
        ],
    )
    .unwrap();

    // d2: 6 edges x 4 faces. Each edge sits in exactly two faces, signed so the
    // two contributions cancel — a consistently oriented closed surface.
    let d2 = CsrMatrix::from_triplets(
        6,
        4,
        &[
            (0, 0, 1i8),
            (0, 1, -1), // edge [0,1] in faces [0,1,2] and [0,1,3]
            (1, 0, 1),
            (1, 2, -1), // edge [0,2] in faces [0,1,2] and [0,2,3]
            (2, 1, 1),
            (2, 2, -1), // edge [0,3] in faces [0,1,3] and [0,2,3]
            (3, 0, 1),
            (3, 3, -1), // edge [1,2] in faces [0,1,2] and [1,2,3]
            (4, 1, 1),
            (4, 3, -1), // edge [1,3] in faces [0,1,3] and [1,2,3]
            (5, 2, 1),
            (5, 3, -1), // edge [2,3] in faces [0,2,3] and [1,2,3]
        ],
    )
    .unwrap();

    let complex: SimplicialComplex<f64> = SimplicialComplex::new(
        vec![vertices(4), edges, faces],
        vec![d1, d2],
        vec![],
        vec![],
    );
    let m = Manifold::new(complex, zeros(14), 0).expect("oriented closed surface");

    assert!(m.is_oriented());
    assert!(
        !m.has_boundary(),
        "every edge of the tetrahedron boundary carries two faces"
    );
    // V - E + F = 4 - 6 + 4 = 2, the Euler characteristic of the 2-sphere.
    assert_eq!(m.euler_characteristic(), 2);
    assert!(m.is_manifold());
}

// ---------------------------------------------------------------------------
// Fixtures over arbitrary vertex labels and hand-oriented top simplices
// ---------------------------------------------------------------------------

/// The complex generated by `tops`, with column `j` of the top boundary operator multiplied by
/// `orientation[j]`. Top simplices are listed in lexicographic order, which is the column order.
fn oriented_complex(tops: &[&[usize]], orientation: &[i8]) -> SimplicialComplex<f64> {
    let dim = tops[0].len() - 1;
    let mut builder = SimplicialComplexBuilder::new(dim);
    for top in tops {
        builder
            .add_simplex(Simplex::new(top.to_vec()))
            .expect("a top simplex of the declared dimension");
    }
    let built: SimplicialComplex<f64> = builder.build().expect("a closed complex");

    let mut boundaries: Vec<CsrMatrix<i8>> = (1..=dim)
        .map(|k| built.boundary_matrix(k).into_owned())
        .collect();
    let top = &boundaries[dim - 1];
    let (rows, cols) = top.shape();
    assert_eq!(cols, orientation.len(), "one sign per top simplex");
    let mut triplets = Vec::new();
    for r in 0..rows {
        for (c, &sign) in orientation.iter().enumerate() {
            let v = top.get_value_at(r, c);
            if v != 0 {
                triplets.push((r, c, v * sign));
            }
        }
    }
    boundaries[dim - 1] = CsrMatrix::from_triplets(rows, cols, &triplets).expect("top boundary");
    SimplicialComplex::new(built.skeletons().clone(), boundaries, vec![], vec![])
}

fn manifold_over(
    complex: SimplicialComplex<f64>,
) -> Result<Manifold<SimplicialComplex<f64>, f64>, TopologyError> {
    let n = complex.total_simplices();
    Manifold::new(complex, zeros(n), 0)
}

fn assert_not_a_manifold(complex: SimplicialComplex<f64>, why: &str) {
    match manifold_over(complex) {
        Err(TopologyError(TopologyErrorEnum::ManifoldError(_))) => {}
        Err(other) => panic!("{why}: expected ManifoldError, got {other:?}"),
        Ok(_) => panic!("{why}: accepted as a manifold"),
    }
}

/// Three triangles on the edge `[1,3]` whose induced signs are `+1, −1, +1`. The sum of the signs
/// is within `±1` and every vertex link has the Euler characteristic of a disk, so only the count
/// of cofaces rejects it.
#[test]
fn three_triangles_on_one_edge_are_rejected_whatever_their_signs() {
    let complex = oriented_complex(&[&[0, 1, 3], &[1, 2, 3], &[1, 3, 4]], &[1, 1, 1]);
    let edge = complex.skeletons()[1]
        .get_index(&Simplex::new(vec![1, 3]))
        .expect("the shared edge");
    let boundary = complex.boundary_matrix(2);
    let signs: Vec<i8> = (0..3).map(|c| boundary.get_value_at(edge, c)).collect();
    assert_eq!(signs, [1, -1, 1]);
    assert_not_a_manifold(complex, "an edge with three triangles");
}

/// Two triangles on a common edge can be oriented whatever signs their columns carry.
#[test]
fn two_triangles_are_oriented_whatever_signs_the_operator_stores() {
    let tops: [&[usize]; 2] = [&[0, 1, 2], &[0, 1, 3]];
    for orientation in [[1, -1], [-1, 1], [1, 1], [-1, -1]] {
        let m = manifold_over(oriented_complex(&tops, &orientation)).expect("a square");
        assert!(m.is_oriented());
        assert!(m.satisfies_link_condition());
        assert!(m.has_boundary());
    }
}

/// The complex generated by `tops`, with the vertex-order signs of the builder.
fn complex_of(tops: &[Vec<usize>]) -> SimplicialComplex<f64> {
    let slices: Vec<&[usize]> = tops.iter().map(Vec::as_slice).collect();
    let mut sorted: Vec<Vec<usize>> = tops.to_vec();
    sorted.iter_mut().for_each(|t| t.sort_unstable());
    sorted.sort();
    sorted.dedup();
    oriented_complex(&slices, &vec![1; sorted.len()])
}

/// A strip of `n` triangles `[i, i+1, i+2]` with labels mod `n`: a Möbius band for odd `n` and an
/// annulus for even `n`. The links of the two are the same, so only the orientation tells them
/// apart.
#[test]
fn a_moebius_band_is_rejected_and_an_annulus_is_not() {
    let strip = |n: usize| -> Vec<Vec<usize>> {
        (0..n).map(|i| vec![i, (i + 1) % n, (i + 2) % n]).collect()
    };
    assert_not_a_manifold(complex_of(&strip(5)), "a Möbius band of five triangles");
    assert_not_a_manifold(complex_of(&strip(7)), "a Möbius band of seven triangles");
    let annulus = manifold_over(complex_of(&strip(8))).expect("an annulus");
    assert!(annulus.is_oriented() && annulus.has_boundary());
    assert_eq!(annulus.euler_characteristic(), 0);
}

/// The six tetrahedra of the Kuhn triangulation of a cube: one per order of the axes.
#[test]
fn the_kuhn_cube_is_an_oriented_ball() {
    let corner = |path: &[usize]| path.iter().map(|axis| 1 << axis).sum::<usize>();
    let tops: Vec<Vec<usize>> = [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ]
    .iter()
    .map(|axes| (0..=3).map(|n| corner(&axes[..n])).collect())
    .collect();
    let cube = manifold_over(complex_of(&tops)).expect("a triangulated cube");
    assert!(cube.is_oriented() && cube.satisfies_link_condition() && cube.has_boundary());
    assert_eq!(cube.euler_characteristic(), 1);
}

/// The seven-vertex torus: 14 triangles `{i, i+1, i+3}` and `{i, i+2, i+3}` mod 7.
fn torus() -> Vec<Vec<usize>> {
    (0..7)
        .flat_map(|i| {
            [
                vec![i, (i + 1) % 7, (i + 3) % 7],
                vec![i, (i + 2) % 7, (i + 3) % 7],
            ]
        })
        .collect()
}

/// The six-vertex real projective plane.
fn projective_plane() -> Vec<Vec<usize>> {
    [
        [0, 1, 2],
        [0, 2, 3],
        [0, 3, 4],
        [0, 4, 5],
        [0, 1, 5],
        [1, 2, 4],
        [2, 3, 5],
        [1, 3, 4],
        [2, 4, 5],
        [1, 3, 5],
    ]
    .iter()
    .map(|t| t.to_vec())
    .collect()
}

/// The cone over `base` with apex `100`.
fn cone(base: &[Vec<usize>]) -> Vec<Vec<usize>> {
    base.iter()
        .map(|top| top.iter().copied().chain([100]).collect())
        .collect()
}

/// The link of a cone's apex is the base. The Euler characteristic of the projective plane is 1,
/// that of a disk, and a sphere beside a torus has 2, that of a sphere, so the count alone does
/// not see that neither base is one.
#[test]
fn a_cone_is_a_manifold_only_over_a_sphere_or_a_disk() {
    let shift = |tops: Vec<Vec<usize>>, by: usize| -> Vec<Vec<usize>> {
        tops.into_iter()
            .map(|t| t.into_iter().map(|v| v + by).collect())
            .collect()
    };
    let sphere = || -> Vec<Vec<usize>> {
        (0..4)
            .map(|i| (0..4).filter(|&v| v != i).collect())
            .collect()
    };

    let surface = manifold_over(complex_of(&torus())).expect("a torus");
    assert!(surface.is_manifold());
    assert_eq!(surface.euler_characteristic(), 0);
    assert_not_a_manifold(
        complex_of(&projective_plane()),
        "a surface without orientation",
    );

    let ball = manifold_over(complex_of(&cone(&sphere()))).expect("the cone over a sphere");
    assert!(ball.satisfies_link_condition());
    assert!(manifold_over(complex_of(&cone(&[vec![0, 1, 2]]))).is_ok());
    assert_not_a_manifold(complex_of(&cone(&torus())), "the cone over a torus");
    assert_not_a_manifold(complex_of(&cone(&projective_plane())), "the cone over RP²");
    let beside = [sphere(), shift(torus(), 10)].concat();
    assert_not_a_manifold(
        complex_of(&cone(&beside)),
        "the cone over a sphere and a torus",
    );
}

/// Every vertex of the link lies on one or two of its edges, and its Euler characteristic is that
/// of an arc, yet it is two pieces.
#[test]
fn a_vertex_link_must_be_connected() {
    // The link of vertex 0 is a circle and an arc: χ = 0 + 1.
    let tops = [vec![0, 1, 2], vec![0, 2, 3], vec![0, 1, 3], vec![0, 4, 5]];
    assert_not_a_manifold(
        complex_of(&tops),
        "a cone and a triangle that meet in the apex",
    );
}

/// In dimension 4 the links are three-dimensional and are recognised by their homology.
#[test]
fn four_dimensional_links_are_compared_by_homology() {
    let simplex_boundary: Vec<Vec<usize>> = (0..5)
        .map(|i| (0..5).filter(|&v| v != i).collect())
        .collect();
    let ball = manifold_over(complex_of(&cone(&simplex_boundary))).expect("a 4-ball");
    assert!(ball.is_oriented() && ball.satisfies_link_condition());
    assert!(manifold_over(complex_of(&[vec![0, 1, 2, 3, 4]])).is_ok());

    // The product of a circle with a 2-sphere: every prism `edge × triangle` is cut along the
    // order of its vertices. The cone over it has an apex link with β₁ = 1 and χ = 0.
    let at = |c: usize, s: usize| 4 * c + s;
    let mut product = Vec::new();
    for (from, to) in [(0, 1), (1, 2), (0, 2)] {
        for skip in 0..4 {
            let t: Vec<usize> = (0..4).filter(|&v| v != skip).collect();
            for turn in 0..3 {
                product.push(
                    (0..=turn)
                        .map(|i| at(from, t[i]))
                        .chain((turn..3).map(|i| at(to, t[i])))
                        .collect::<Vec<usize>>(),
                );
            }
        }
    }
    let closed = manifold_over(complex_of(&product)).expect("a circle times a sphere");
    assert!(closed.is_manifold());
    assert_not_a_manifold(
        complex_of(&cone(&product)),
        "the cone over a circle times a sphere",
    );
}

/// Vertex labels are names, not positions. A segment labelled `[5,6]` is a 1-manifold, and two
/// triangles meeting in one vertex are not a surface under any labels.
#[test]
fn the_link_condition_follows_vertex_labels() {
    let segment = manifold_over(oriented_complex(&[&[5, 6]], &[1])).expect("a segment");
    assert!(segment.satisfies_link_condition());

    assert_not_a_manifold(
        oriented_complex(&[&[0, 1, 2], &[2, 3, 4]], &[1, 1]),
        "two triangles pinched at vertex 2",
    );
    assert_not_a_manifold(
        oriented_complex(&[&[10, 20, 30], &[30, 40, 50]], &[1, 1]),
        "two triangles pinched at vertex 30",
    );
}

/// A ball triangulated with one interior vertex: the link of the centre is the boundary of a
/// tetrahedron, a 2-sphere, and the link of each corner is a disk.
#[test]
fn an_interior_vertex_of_a_ball_has_a_sphere_as_its_link() {
    let complex = oriented_complex(
        &[&[0, 1, 2, 4], &[0, 1, 3, 4], &[0, 2, 3, 4], &[1, 2, 3, 4]],
        &[1, -1, 1, -1],
    );
    let m = manifold_over(complex).expect("a triangulated ball");
    assert!(m.is_oriented());
    assert!(m.satisfies_link_condition());
    assert!(m.has_boundary());
    // 5 − 10 + 10 − 4: a ball is contractible.
    assert_eq!(m.euler_characteristic(), 1);
}

/// An isolated vertex has an empty link, which is neither a 2-sphere nor a disk.
#[test]
fn an_isolated_vertex_beside_a_tetrahedron_is_rejected() {
    let mut builder = SimplicialComplexBuilder::new(3);
    for s in [vec![0, 1, 2, 3], vec![4]] {
        builder.add_simplex(Simplex::new(s)).expect("simplex");
    }
    assert_not_a_manifold(builder.build().expect("complex"), "an isolated vertex");
}

/// A closed polygon has no boundary; removing one edge leaves two boundary vertices.
#[test]
fn a_cycle_has_no_boundary_and_a_path_does() {
    let cycle = manifold_over(oriented_complex(&[&[0, 1], &[0, 2], &[1, 2]], &[1, -1, 1]))
        .expect("a coherently oriented cycle");
    assert!(!cycle.has_boundary());
    assert!(cycle.is_manifold());
    assert_eq!(cycle.euler_characteristic(), 0);

    let path =
        manifold_over(oriented_complex(&[&[0, 1], &[1, 2]], &[1, 1])).expect("a coherent path");
    assert!(path.has_boundary());
    assert!(!path.is_manifold());
    assert_eq!(path.euler_characteristic(), 1);
}

/// A complex holds its skeletons in the order the caller lists them. The top simplices are those
/// of the highest dimension, wherever they stand.
#[test]
fn the_top_simplices_are_found_by_dimension() {
    let in_order = |tops: &[Vec<usize>], order: [usize; 3]| {
        let skeletons = complex_of(tops).skeletons().clone();
        SimplicialComplex::new(
            order.map(|k| skeletons[k].clone()).to_vec(),
            vec![],
            vec![],
            vec![],
        )
    };
    let strip = |n: usize| -> Vec<Vec<usize>> {
        (0..n).map(|i| vec![i, (i + 1) % n, (i + 2) % n]).collect()
    };
    for order in [[0, 1, 2], [0, 2, 1], [2, 1, 0]] {
        assert_not_a_manifold(in_order(&strip(5), order), "a Möbius band");
        assert!(
            manifold_over(in_order(&strip(8), order)).is_ok(),
            "{order:?}"
        );
    }
}

/// A simplicial complex holds the faces of its simplices, in the skeletons of their dimension.
#[test]
fn a_complex_without_the_faces_of_its_simplices_is_rejected() {
    let cells = |dim: usize, cells: &[&[usize]]| {
        Skeleton::new(
            dim,
            cells.iter().map(|c| Simplex::new(c.to_vec())).collect(),
        )
    };
    let complex = |skeletons| SimplicialComplex::new(skeletons, vec![], vec![], vec![]);
    let edges: &[&[usize]] = &[&[0, 1], &[0, 2], &[1, 2]];
    let triangle = || cells(2, &[&[0, 1, 2]]);

    assert!(manifold_over(complex(vec![vertices(3), cells(1, edges), triangle()])).is_ok());
    for (skeletons, why) in [
        (vec![vertices(3), triangle()], "no 1-skeleton"),
        (vec![vertices(3), cells(1, &[]), triangle()], "no edges"),
        (
            vec![vertices(3), cells(1, &edges[..2]), triangle()],
            "an edge is missing",
        ),
        (
            vec![vertices(2), cells(1, edges), triangle()],
            "a vertex is missing",
        ),
        (vec![vertices(1), cells(1, &[&[0, 1]])], "half a segment"),
        (vec![cells(0, &[&[0, 1]])], "an edge among the vertices"),
    ] {
        assert_not_a_manifold(complex(skeletons), why);
    }
}
