/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The builder's operators against the known homology of spheres and closed surfaces.
//!
//! Betti numbers over ℚ and 𝔽₂ (Hatcher, *Algebraic Topology*, §2.2 and §3.A):
//!
//! | space        | ℚ         | 𝔽₂        | χ |
//! |--------------|-----------|-----------|---|
//! | Sⁿ           | 1, 0…0, 1 | 1, 0…0, 1 | 1 + (−1)ⁿ |
//! | torus        | 1, 2, 1   | 1, 2, 1   | 0 |
//! | ℝP²          | 1, 0, 0   | 1, 1, 1   | 1 |
//! | Klein bottle | 1, 1, 0   | 1, 2, 1   | 0 |

use deep_causality_topology::{
    Cell, ChainComplex, Gf2Chain, HomologyField, Simplex, SimplicialComplex,
    SimplicialComplexBuilder,
};

struct Space {
    name: &'static str,
    facets: Vec<Vec<usize>>,
    cells: Vec<usize>,
    rational: Vec<usize>,
    gf2: Vec<usize>,
}

/// The boundary of the `(n + 1)`-simplex.
fn sphere(n: usize, name: &'static str, cells: Vec<usize>) -> Space {
    let facets = (0..n + 2)
        .map(|omit| (0..n + 2).filter(|v| *v != omit).collect())
        .collect();
    let mut betti = vec![0; n + 1];
    betti[0] = 1;
    betti[n] = 1;
    Space {
        name,
        facets,
        cells,
        rational: betti.clone(),
        gf2: betti,
    }
}

/// The seven-vertex torus of Möbius: `{i, i+1, i+3}` and `{i, i+2, i+3}` modulo 7.
fn torus() -> Space {
    let facets = (0..7)
        .flat_map(|i| {
            [
                vec![i, (i + 1) % 7, (i + 3) % 7],
                vec![i, (i + 2) % 7, (i + 3) % 7],
            ]
        })
        .collect();
    Space {
        name: "torus",
        facets,
        cells: vec![7, 21, 14],
        rational: vec![1, 2, 1],
        gf2: vec![1, 2, 1],
    }
}

/// The six-vertex projective plane, the quotient of the icosahedron by its antipodal map.
fn projective_plane() -> Space {
    let facets = [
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
    .map(|f| f.to_vec())
    .to_vec();
    Space {
        name: "projective plane",
        facets,
        cells: vec![6, 15, 10],
        rational: vec![1, 0, 0],
        gf2: vec![1, 1, 1],
    }
}

/// A 4 × 4 grid of squares, each cut along a diagonal, with the last column glued to the first
/// upside down.
fn klein_bottle() -> Space {
    let vertex = |i: usize, j: usize| {
        let j = if i == 4 { (4 - j % 4) % 4 } else { j % 4 };
        4 * (i % 4) + j
    };
    let mut facets = Vec::new();
    for i in 0..4 {
        for j in 0..4 {
            let (a, b) = (vertex(i, j), vertex(i + 1, j));
            let (c, d) = (vertex(i, j + 1), vertex(i + 1, j + 1));
            facets.push(vec![a, b, d]);
            facets.push(vec![a, c, d]);
        }
    }
    Space {
        name: "Klein bottle",
        facets,
        cells: vec![16, 48, 32],
        rational: vec![1, 1, 0],
        gf2: vec![1, 2, 1],
    }
}

fn spaces() -> Vec<Space> {
    vec![
        sphere(1, "circle", vec![3, 3]),
        sphere(2, "sphere", vec![4, 6, 4]),
        sphere(3, "3-sphere", vec![5, 10, 10, 5]),
        torus(),
        projective_plane(),
        klein_bottle(),
    ]
}

/// Builds the complex of the facets with every vertex `v` renamed to `label(v)`.
fn build(space: &Space, label: impl Fn(usize) -> usize) -> SimplicialComplex<f64> {
    let mut builder = SimplicialComplexBuilder::new(space.cells.len() - 1);
    for facet in &space.facets {
        builder
            .add_simplex(Simplex::new(facet.iter().map(|&v| label(v)).collect()))
            .expect("the facet fits the builder's dimension");
    }
    builder.build().expect("the builder closes under faces")
}

fn betti(complex: &SimplicialComplex<f64>, field: HomologyField) -> Vec<usize> {
    (0..=complex.max_dim())
        .map(|k| {
            complex
                .betti_number_over(k, field)
                .expect("small integer ranks")
        })
        .collect()
}

#[test]
fn test_betti_numbers_and_euler_characteristic_of_known_spaces() {
    for space in spaces() {
        let complex = build(&space, |v| v);
        let cells: Vec<usize> = (0..=complex.max_dim())
            .map(|k| complex.num_cells(k))
            .collect();
        assert_eq!(cells, space.cells, "{}", space.name);
        assert_eq!(
            betti(&complex, HomologyField::Rational),
            space.rational,
            "{} over Q",
            space.name
        );
        assert_eq!(
            betti(&complex, HomologyField::Gf2),
            space.gf2,
            "{} over F2",
            space.name
        );
        let chi: i64 = space
            .rational
            .iter()
            .enumerate()
            .map(|(k, &b)| if k % 2 == 0 { b as i64 } else { -(b as i64) })
            .sum();
        assert_eq!(complex.euler_characteristic(), chi, "{}", space.name);
    }
}

#[test]
fn test_homology_does_not_depend_on_the_vertex_labels() {
    for space in spaces() {
        // Reversed and spread out, so both the vertex order and the label gaps change.
        let complex = build(&space, |v| 100 - 3 * v);
        assert_eq!(betti(&complex, HomologyField::Rational), space.rational);
        assert_eq!(betti(&complex, HomologyField::Gf2), space.gf2);
    }
}

#[test]
fn test_the_boundary_of_a_boundary_is_zero() {
    for space in spaces() {
        let complex = build(&space, |v| v);
        for k in 1..complex.max_dim() {
            let (outer, inner) = (complex.boundary_matrix(k), complex.boundary_matrix(k + 1));
            for col in 0..inner.shape().1 {
                for row in 0..outer.shape().0 {
                    let sum: i32 = (0..inner.shape().0)
                        .map(|m| {
                            i32::from(outer.get_value_at(row, m))
                                * i32::from(inner.get_value_at(m, col))
                        })
                        .sum();
                    assert_eq!(sum, 0, "{}: d_{k} d_{} [{row}, {col}]", space.name, k + 1);
                }
            }
        }
    }
}

#[test]
fn test_operators_are_the_cell_boundary_and_its_transpose() {
    for space in spaces() {
        let complex = build(&space, |v| v);
        for k in 1..=complex.max_dim() {
            let d = complex.boundary_matrix(k);
            let lower: Vec<Simplex> = complex.skeletons()[k - 1].simplices().clone();
            for (col, simplex) in complex.skeletons()[k].simplices().iter().enumerate() {
                let faces = simplex.boundary();
                for (row, face) in lower.iter().enumerate() {
                    let sign = faces.iter().find(|(f, _)| f == face).map_or(0, |(_, s)| *s);
                    assert_eq!(d.get_value_at(row, col), sign, "{} d_{k}", space.name);
                }
            }
            assert_eq!(*complex.coboundary_matrix(k - 1), d.transpose());
        }
    }
}

#[test]
fn test_the_coboundary_is_the_transposed_boundary_at_every_grade() {
    for space in spaces() {
        let complex = build(&space, |v| v);
        for k in 0..=complex.max_dim() + 1 {
            assert_eq!(
                *complex.coboundary_matrix(k),
                complex.boundary_matrix(k + 1).transpose(),
                "{} grade {k}",
                space.name
            );
        }
        let top = complex.coboundary_matrix(complex.max_dim());
        assert_eq!(top.shape(), (0, complex.num_cells(complex.max_dim())));
        assert_eq!(complex.coboundary_matrix(usize::MAX).shape(), (0, 0));
    }
}

#[test]
fn test_cohomology_has_the_dimension_of_homology_over_gf2() {
    for space in spaces() {
        let complex = build(&space, |v| v);
        for (k, &expected) in space.gf2.iter().enumerate() {
            let cycles: Vec<Gf2Chain<u64>> =
                complex.homology_representatives(k).expect("F2 elimination");
            let cocycles: Vec<Gf2Chain<u64>> = complex
                .cohomology_representatives(k)
                .expect("F2 elimination");
            assert_eq!(cycles.len(), expected, "{} H_{k}", space.name);
            assert_eq!(cocycles.len(), expected, "{} H^{k}", space.name);
            // The pairing of homology with cohomology over a field is perfect.
            for cycle in &cycles {
                assert!(
                    complex
                        .dual_representative(cycle, k)
                        .expect("a k-chain")
                        .is_some(),
                    "{} H_{k}",
                    space.name
                );
            }
        }
    }
}
