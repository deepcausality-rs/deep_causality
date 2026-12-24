/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Homology and cohomology representatives over 𝔽₂.
//!
//! A basis of a quotient is not canonical: which vectors come back depends on the elimination
//! order, so there is nothing to diff against a stored answer. What is fixed, and what these tests
//! assert, are the invariants that make the vectors a basis at all:
//!
//! 1. **The count is `β_k` over 𝔽₂**, which the fixtures carry from Hatcher, *Algebraic Topology*,
//!    and which no code here produced.
//! 2. **Every representative is a cycle**: `∂ₖ γ = 0` over 𝔽₂.
//! 3. **No non-empty combination is a boundary**: adjoining the representatives to a basis of
//!    `im ∂ₖ₊₁` raises the rank by exactly their number, so each is independent modulo boundaries.
//!
//! Together those pin the basis without pinning the arbitrary part of it.

use deep_causality_homology::utils_tests::{SimplicialFixture, reference_spaces};
use deep_causality_homology::{ChainComplex, Gf2Chain, HomologyError, HomologyField};
use deep_causality_linear::{
    CsrMatrix, MatrixBuild, MatrixView, PackedGf2, csr_to_packed_gf2_mod2, rank_gf2,
};
use deep_causality_num::{Gf2, NaturalNumber};

type W = u64;

/// Whether `m γ = 0` over 𝔽₂.
fn annihilates<V: NaturalNumber>(m: &CsrMatrix<i8>, gamma: &Gf2Chain<V>) -> bool {
    let support: Vec<usize> = gamma.support().collect();
    (0..m.shape().0).all(|r| {
        support
            .iter()
            .filter(|&&c| m.get(r, c).unwrap() % 2 != 0)
            .count()
            % 2
            == 0
    })
}

/// The 𝔽₂ rank of the columns of `m`, without and with `extra` adjoined as further columns.
fn rank_without_and_with<V: NaturalNumber>(
    m: &CsrMatrix<i8>,
    extra: &[Gf2Chain<V>],
) -> (usize, usize) {
    let (rows, cols) = m.shape();
    let mut joined = PackedGf2::<W>::zeros(rows, cols + extra.len());
    for c in 0..cols {
        for r in 0..rows {
            if m.get(r, c).unwrap() % 2 != 0 {
                joined.set(r, c, Gf2::ONE).unwrap();
            }
        }
    }
    let base_rank = rank_gf2(&joined).unwrap();
    for (i, g) in extra.iter().enumerate() {
        for r in g.support() {
            joined.set(r, cols + i, Gf2::ONE).unwrap();
        }
    }
    (base_rank, rank_gf2(&joined).unwrap())
}

#[test]
fn test_representative_count_is_the_gf2_betti_number_everywhere() {
    // The count is the one part of the answer that is canonical, and the fixtures carry it from
    // Hatcher rather than from this implementation.
    for (fixture, _rational, gf2) in reference_spaces() {
        for (k, &expected) in gf2.iter().enumerate() {
            let reps = fixture.homology_representatives::<W>(k).unwrap();
            assert_eq!(
                reps.len(),
                expected,
                "{} H_{} should have rank {}",
                fixture.name(),
                k,
                expected
            );
            // And it agrees with the rank-nullity path, which never builds a kernel.
            assert_eq!(
                reps.len(),
                fixture.betti_number_over(k, HomologyField::Gf2).unwrap(),
                "{} H_{} disagrees with betti_number_over",
                fixture.name(),
                k
            );
        }
    }
}

#[test]
fn test_every_representative_is_a_cycle() {
    for (fixture, _rational, gf2) in reference_spaces() {
        for k in 0..gf2.len() {
            for gamma in fixture.homology_representatives::<W>(k).unwrap() {
                assert!(
                    annihilates(&fixture.boundary_matrix(k), &gamma),
                    "{} H_{}: a representative is not a cycle",
                    fixture.name(),
                    k
                );
                assert_eq!(gamma.degree(), k);
                assert_eq!(gamma.len(), fixture.num_cells(k));
            }
        }
    }
}

#[test]
fn test_representatives_are_independent_modulo_boundaries() {
    // Adjoining r representatives to a basis of im ∂ₖ₊₁ must raise the rank by exactly r. Anything
    // less means one of them is a boundary, or two differ by one.
    for (fixture, _rational, gf2) in reference_spaces() {
        for k in 0..gf2.len() {
            let reps = fixture.homology_representatives::<W>(k).unwrap();
            if reps.is_empty() {
                continue;
            }
            let (base, joined) = rank_without_and_with(&fixture.boundary_matrix(k + 1), &reps);
            assert_eq!(
                joined - base,
                reps.len(),
                "{} H_{}: {} representatives raised the rank by {}",
                fixture.name(),
                k,
                reps.len(),
                joined - base
            );
        }
    }
}

#[test]
fn test_a_boundary_is_never_returned_as_a_representative() {
    // The sharpest single case: on the 2-sphere H_1 is trivial, so every 1-cycle is a boundary and
    // the basis must be empty even though ker ∂₁ is not.
    let (sphere, _q, _f) = reference_spaces()
        .into_iter()
        .find(|(f, _, _)| f.name() == "sphere_2")
        .expect("the fixture set carries sphere_2");
    assert!(sphere.homology_representatives::<W>(1).unwrap().is_empty());
    // And ker ∂₁ is genuinely non-trivial there, so the emptiness is a quotient result rather than
    // an empty kernel.
    let d1 = csr_to_packed_gf2_mod2::<W>(&sphere.boundary_matrix(1));
    assert!(d1.cols() > rank_gf2(&d1).unwrap());
}

// ---------------------------------------------------------------------------
// Cohomology, and the Poincaré-dual pairing.
// ---------------------------------------------------------------------------

#[test]
fn test_cohomology_ranks_match_homology_over_a_field() {
    // Over a field, H^k and H_k have the same dimension: the universal coefficient theorem's Ext
    // term vanishes. That is an external identity, not a reading of this code, and it cross-checks
    // the cohomology path against the homology one.
    for (fixture, _rational, gf2) in reference_spaces() {
        for (k, &expected) in gf2.iter().enumerate() {
            assert_eq!(
                fixture.cohomology_representatives::<W>(k).unwrap().len(),
                expected,
                "{} H^{} should have rank {}",
                fixture.name(),
                k,
                expected
            );
        }
    }
}

#[test]
fn test_cohomology_representatives_are_cocycles_independent_modulo_coboundaries() {
    for (fixture, _rational, gf2) in reference_spaces() {
        for k in 0..gf2.len() {
            let reps = fixture.cohomology_representatives::<W>(k).unwrap();
            for c in &reps {
                assert!(
                    annihilates(&fixture.coboundary_matrix(k), c),
                    "{} H^{k}: a representative is not a cocycle",
                    fixture.name()
                );
                assert_eq!((c.degree(), c.len()), (k, fixture.num_cells(k)));
            }
            // At grade 0 there is no coboundary, so the classes are independent on their own.
            let image = match k.checked_sub(1) {
                Some(below) => fixture.coboundary_matrix(below).into_owned(),
                None => CsrMatrix::zero(fixture.num_cells(0), 0),
            };
            let (base, joined) = rank_without_and_with(&image, &reps);
            assert_eq!(joined - base, reps.len(), "{} H^{k}", fixture.name());
        }
    }
}

#[test]
fn test_the_pairing_of_homology_with_cohomology_is_perfect() {
    // Over a field H^k is the dual space of H_k, so the matrix ⟨γᵢ, cⱼ⟩ is invertible for any
    // choice of the two bases.
    for (fixture, _rational, gf2) in reference_spaces() {
        for (k, &beta) in gf2.iter().enumerate() {
            let cycles = fixture.homology_representatives::<W>(k).unwrap();
            let cocycles = fixture.cohomology_representatives::<W>(k).unwrap();
            let mut pairing = PackedGf2::<W>::zeros(beta, beta);
            for (i, gamma) in cycles.iter().enumerate() {
                for (j, c) in cocycles.iter().enumerate() {
                    pairing.set(i, j, gamma.inner(c).unwrap()).unwrap();
                }
            }
            assert_eq!(
                rank_gf2(&pairing).unwrap(),
                beta,
                "{} grade {k}",
                fixture.name()
            );
        }
    }
}

#[test]
fn test_every_homology_class_has_a_dual_cocycle_pairing_to_one() {
    for (fixture, _rational, gf2) in reference_spaces() {
        for k in 0..gf2.len() {
            for gamma in fixture.homology_representatives::<W>(k).unwrap() {
                let dual = fixture
                    .dual_representative::<W>(&gamma, k)
                    .unwrap()
                    .expect("a non-zero class pairs to one with some cocycle");
                assert_eq!(
                    gamma.inner(&dual).unwrap(),
                    Gf2::ONE,
                    "{} grade {k}: the returned dual does not pair to one",
                    fixture.name()
                );
                assert!(
                    annihilates(&fixture.coboundary_matrix(k), &dual),
                    "{} grade {k}: the returned dual is not a cocycle",
                    fixture.name()
                );
                assert_eq!(dual.degree(), k);
            }
        }
    }
}

#[test]
fn test_the_dual_of_a_chain_from_another_group_is_refused() {
    // The sphere has H^1 = 0, so there the group is refused with no class to pair against. The
    // torus has two 1-classes.
    for (fixture, _rational, _gf2) in reference_spaces() {
        if !["sphere_2", "torus_2"].contains(&fixture.name()) {
            continue;
        }
        let n = fixture.num_cells(1);
        for (degree, len) in [(1, n + 1), (1, n - 1), (2, n), (0, n)] {
            let foreign = Gf2Chain::<W>::zeros(len, degree);
            assert_eq!(
                fixture.dual_representative(&foreign, 1),
                Err(HomologyError::ChainGroupMismatch(format!(
                    "chains in C_{degree} of dimension {len} and C_1 of dimension {n} have no \
                     common operation"
                ))),
                "{}",
                fixture.name()
            );
        }
        let zero = Gf2Chain::<W>::zeros(n, 1);
        assert_eq!(fixture.dual_representative(&zero, 1), Ok(None));
    }
}

#[test]
fn test_a_boundary_has_no_dual() {
    // The pairing descends to homology, so a boundary pairs to zero with every cocycle. On the
    // torus the whole of C_2 is a cycle; take a 1-boundary by pushing a 2-cell down.
    let (torus, _q, _f) = reference_spaces()
        .into_iter()
        .find(|(f, _, _)| f.name() == "torus_2")
        .expect("the fixture set carries torus_2");
    let d2 = csr_to_packed_gf2_mod2::<W>(&torus.boundary_matrix(2));
    let boundary = Gf2Chain::<W>::from_column(&d2, 0, 1).unwrap();
    assert!(
        torus
            .dual_representative::<W>(&boundary, 1)
            .unwrap()
            .is_none()
    );
}

#[test]
fn test_the_torus_has_two_independent_one_classes_each_with_a_dual() {
    // β₁(T²) = 2 over 𝔽₂, and the intersection pairing on a closed orientable surface is
    // non-degenerate, so every class has a dual. Both facts are Hatcher's, not this code's.
    let (torus, _q, gf2) = reference_spaces()
        .into_iter()
        .find(|(f, _, _)| f.name() == "torus_2")
        .expect("the fixture set carries torus_2");
    assert_eq!(gf2[1], 2);
    let reps = torus.homology_representatives::<W>(1).unwrap();
    assert_eq!(reps.len(), 2);
    for gamma in &reps {
        assert!(
            torus.dual_representative::<W>(gamma, 1).unwrap().is_some(),
            "a torus 1-class has no dual, so the pairing came out degenerate"
        );
    }
}

#[test]
fn test_degenerate_grades_yield_no_representatives() {
    let (point, _q, _f) = reference_spaces()
        .into_iter()
        .find(|(f, _, _)| f.name() == "point")
        .expect("the fixture set carries point");
    // Above the top grade there are no cells, so no classes.
    assert!(point.homology_representatives::<W>(5).unwrap().is_empty());
    assert!(point.cohomology_representatives::<W>(5).unwrap().is_empty());
}

// ---------------------------------------------------------------------------
// Storage words and word boundaries.
// ---------------------------------------------------------------------------

/// The classes of the circle with `n` edges, which are known in closed form.
fn assert_the_classes_of_a_polygon<V: NaturalNumber>(n: usize) {
    let edges: Vec<[usize; 2]> = (0..n).map(|i| [i, (i + 1) % n]).collect();
    let facets: Vec<&[usize]> = edges.iter().map(|e| &e[..]).collect();
    let polygon = SimplicialFixture::new("polygon", &facets);

    // The one non-zero 1-cycle runs through every edge, and no 2-cell bounds it.
    let cycles = polygon.homology_representatives::<V>(1).unwrap();
    assert_eq!(cycles.len(), 1);
    assert_eq!(
        cycles[0].support().collect::<Vec<_>>(),
        (0..n).collect::<Vec<_>>()
    );

    // The one non-zero 0-cocycle is constant on the vertices.
    let constant = polygon.cohomology_representatives::<V>(0).unwrap();
    assert_eq!(constant.len(), 1);
    assert_eq!(constant[0].weight(), n);

    // A 0-chain is a boundary exactly when its weight is even, and a 1-cochain is a coboundary
    // exactly when its weight is even.
    let points = polygon.homology_representatives::<V>(0).unwrap();
    assert_eq!(points.len(), 1);
    assert_eq!(points[0].weight() % 2, 1);
    let cuts = polygon.cohomology_representatives::<V>(1).unwrap();
    assert_eq!(cuts.len(), 1);
    assert_eq!(cuts[0].weight() % 2, 1);
}

#[test]
fn test_the_classes_of_a_polygon_across_word_boundaries() {
    for n in [3usize, 63, 64, 65, 129] {
        assert_the_classes_of_a_polygon::<u8>(n);
        assert_the_classes_of_a_polygon::<u16>(n);
        assert_the_classes_of_a_polygon::<u32>(n);
        assert_the_classes_of_a_polygon::<u64>(n);
    }
}
