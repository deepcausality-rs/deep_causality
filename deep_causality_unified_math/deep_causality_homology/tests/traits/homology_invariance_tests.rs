/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Homology as an invariant: the laws that hold between complexes, and published values on
//! complexes assembled here from explicit simplices.
//!
//! The surfaces are discs attached to a wedge of circles along a word, the construction of
//! Hatcher, *Algebraic Topology*, Examples 2.36 and 2.37. With one 0-cell, `g` 1-cells and one
//! 2-cell, `∂₁ = 0` and `∂₂` holds the exponent sum of each letter, so the homology is read off the
//! word over any field.

use deep_causality_homology::utils_tests::SimplicialFixture;
use deep_causality_homology::{ChainComplex, Gf2Chain, HomologyError, HomologyField};
use deep_causality_linear::{CsrMatrix, MatrixView};
use std::borrow::Cow;
use std::collections::BTreeMap;

type Facets = Vec<Vec<usize>>;
type Triplets = Vec<(usize, usize, i8)>;

fn complex(name: &'static str, facets: &Facets) -> SimplicialFixture {
    let refs: Vec<&[usize]> = facets.iter().map(Vec::as_slice).collect();
    SimplicialFixture::new(name, &refs)
}

/// `β_0 ..= β_max` over `field`, after checking that the grade above the top has none.
fn betti(cx: &impl ChainComplex, field: HomologyField) -> Vec<usize> {
    let top = cx.max_dim();
    let at = |k| {
        cx.betti_number_over(k, field)
            .expect("the elimination stays in range")
    };
    assert_eq!(at(top + 1), 0, "no homology above the top grade");
    (0..=top).map(at).collect()
}

fn both(cx: &impl ChainComplex) -> (Vec<usize>, Vec<usize>) {
    (
        betti(cx, HomologyField::Rational),
        betti(cx, HomologyField::Gf2),
    )
}

fn entries(m: &CsrMatrix<i8>) -> Triplets {
    let (rows, cols) = m.shape();
    (0..rows)
        .flat_map(|r| (0..cols).map(move |c| (r, c)))
        .map(|(r, c)| (r, c, m.get(r, c).expect("in range")))
        .filter(|&(_, _, v)| v != 0)
        .collect()
}

/// `∂ₖ ∘ ∂ₖ₊₁ = 0` over ℤ, at every grade.
fn assert_chain_condition(cx: &impl ChainComplex, what: &str) {
    for k in 0..=cx.max_dim() {
        let outer = entries(&cx.boundary_matrix(k));
        let mut product: BTreeMap<(usize, usize), i64> = BTreeMap::new();
        for (mid, col, b) in entries(&cx.boundary_matrix(k + 1)) {
            for &(row, _, a) in outer.iter().filter(|&&(_, c, _)| c == mid) {
                *product.entry((row, col)).or_default() += i64::from(a) * i64::from(b);
            }
        }
        assert!(
            product.values().all(|&v| v == 0),
            "{what}: ∂_{k} ∂_{}",
            k + 1
        );
    }
}

/// A complex given by its cell counts and boundary matrices, with no cells behind it.
struct MatrixComplex {
    cells: Vec<usize>,
    /// `boundaries[k]` holds the entries of `∂ₖ`.
    boundaries: Vec<Triplets>,
}

impl ChainComplex for MatrixComplex {
    fn num_cells(&self, k: usize) -> usize {
        self.cells.get(k).copied().unwrap_or(0)
    }

    fn max_dim(&self) -> usize {
        self.cells.len() - 1
    }

    fn boundary_matrix(&self, k: usize) -> Cow<'_, CsrMatrix<i8>> {
        let rows = k.checked_sub(1).map_or(0, |below| self.num_cells(below));
        let t = self.boundaries.get(k).map_or(&[][..], Vec::as_slice);
        Cow::Owned(CsrMatrix::from_triplets(rows, self.num_cells(k), t).expect("in range"))
    }

    fn coboundary_matrix(&self, k: usize) -> Cow<'_, CsrMatrix<i8>> {
        Cow::Owned(self.boundary_matrix(k + 1).transpose())
    }
}

// ------------------------------------------------------------------- spaces from attaching words

/// A disc attached to a wedge of circles along `word`; letter `±g` runs along circle `g`.
///
/// Each circle is a triangle through vertex 0. The disc is a collar of triangles between the word
/// and a ring of fresh vertices, closed by a cone, so no two of its triangles coincide however
/// often the word repeats an edge.
fn disc_on_word(word: &[i32]) -> Facets {
    let circles = word.iter().map(|l| l.unsigned_abs() as usize).max();
    let circles = circles.expect("the word is not empty");
    let rim: Vec<usize> = word
        .iter()
        .flat_map(|&l| {
            let p = 2 * l.unsigned_abs() as usize - 1;
            if l > 0 { [0, p, p + 1] } else { [0, p + 1, p] }
        })
        .collect();
    let ring = 1 + 2 * circles;
    let n = rim.len();
    (0..n)
        .flat_map(|i| {
            let j = (i + 1) % n;
            [
                vec![rim[i], rim[j], ring + i],
                vec![rim[j], ring + i, ring + j],
                vec![ring + i, ring + j, ring + n],
            ]
        })
        .collect()
}

/// `(name, word, β over ℚ, β over 𝔽₂)`.
type WordSpace = (
    &'static str,
    &'static [i32],
    &'static [usize],
    &'static [usize],
);

const WORD_SPACES: &[WordSpace] = &[
    ("disc", &[1], &[1, 0, 0], &[1, 0, 0]),
    // The attaching map is null-homotopic, so the disc closes up to a sphere on the circle.
    ("circle wedge sphere", &[1, -1], &[1, 1, 1], &[1, 1, 1]),
    ("projective plane", &[1, 1], &[1, 0, 0], &[1, 1, 1]),
    ("torus", &[1, 2, -1, -2], &[1, 2, 1], &[1, 2, 1]),
    ("Klein bottle", &[1, 2, 1, -2], &[1, 1, 0], &[1, 2, 1]),
    (
        "orientable surface of genus 2",
        &[1, 2, -1, -2, 3, 4, -3, -4],
        &[1, 4, 1],
        &[1, 4, 1],
    ),
    (
        "non-orientable surface of genus 3",
        &[1, 1, 2, 2, 3, 3],
        &[1, 2, 0],
        &[1, 3, 1],
    ),
    // H₁ = ℤ/3 has odd torsion, which neither field sees.
    ("Moore space of Z/3", &[1, 1, 1], &[1, 0, 0], &[1, 0, 0]),
    // H₁ = ℤ/4 contributes one class over 𝔽₂, as ℤ/2 does.
    ("Moore space of Z/4", &[1, 1, 1, 1], &[1, 0, 0], &[1, 1, 1]),
    // Contractible, with no free face to collapse from.
    ("dunce cap", &[1, 1, -1], &[1, 0, 0], &[1, 0, 0]),
];

#[test]
fn test_spaces_built_from_attaching_words_have_their_published_betti_numbers() {
    for &(name, word, over_q, over_f2) in WORD_SPACES {
        let cx = complex(name, &disc_on_word(word));
        assert_chain_condition(&cx, name);
        assert_eq!(both(&cx), (over_q.to_vec(), over_f2.to_vec()), "{name}");

        // One 0-cell, one 1-cell per letter, one 2-cell.
        let letters = word.iter().map(|l| l.abs()).max().expect("non-empty");
        assert_eq!(
            cx.euler_characteristic(),
            2 - i64::from(letters),
            "{name}: χ"
        );
    }
}

// ---------------------------------------------------------------------------------- invariance

/// Renaming the vertices reorders the cells of every grade and flips incidence signs.
#[test]
fn test_relabelling_the_vertices_keeps_the_betti_numbers() {
    for &(name, word, over_q, over_f2) in WORD_SPACES {
        let facets = disc_on_word(word);
        // Multiplication by 37 is a bijection mod 101, and every label is below 101.
        assert!(facets.iter().flatten().all(|&v| v < 101));
        let renamed: Facets = facets
            .iter()
            .map(|f| f.iter().map(|v| v * 37 % 101).collect())
            .collect();
        let (plain, moved) = (complex(name, &facets), complex(name, &renamed));
        assert_ne!(
            plain.boundary_matrix(2),
            moved.boundary_matrix(2),
            "{name}: the relabelling must change the matrices"
        );
        assert_eq!(both(&moved), (over_q.to_vec(), over_f2.to_vec()), "{name}");
    }
}

/// Reversing a cell negates its row in `∂ₖ₊₁` and its column in `∂ₖ`.
#[test]
fn test_reorienting_and_reordering_cells_keeps_the_betti_numbers() {
    let sign = |k: usize, i: usize| if (i * i + k) % 3 == 1 { -1i8 } else { 1 };
    for &(name, word, over_q, over_f2) in WORD_SPACES {
        let cx = complex(name, &disc_on_word(word));
        let cells: Vec<usize> = (0..=cx.max_dim()).map(|k| cx.num_cells(k)).collect();
        let boundaries: Vec<Triplets> = (0..cells.len())
            .map(|k| {
                entries(&cx.boundary_matrix(k))
                    .into_iter()
                    .map(|(r, c, v)| {
                        let turned = v * sign(k - 1, r) * sign(k, c);
                        (cells[k - 1] - 1 - r, cells[k] - 1 - c, turned)
                    })
                    .collect()
            })
            .collect();
        let turned = MatrixComplex { cells, boundaries };
        assert_ne!(cx.boundary_matrix(1), turned.boundary_matrix(1), "{name}");
        assert_chain_condition(&turned, name);
        assert_eq!(both(&turned), (over_q.to_vec(), over_f2.to_vec()), "{name}");
    }
}

/// Every chain of faces ending in `facet`, each face named by its number in `names`.
fn flags(facet: &[usize], names: &mut BTreeMap<Vec<usize>, usize>) -> Facets {
    let next = names.len();
    let id = *names.entry(facet.to_vec()).or_insert(next);
    if facet.len() == 1 {
        return vec![vec![id]];
    }
    (0..facet.len())
        .flat_map(|dropped| {
            let mut face = facet.to_vec();
            face.remove(dropped);
            flags(&face, names)
        })
        .map(|mut flag| {
            flag.push(id);
            flag
        })
        .collect()
}

/// The barycentric subdivision has one vertex per simplex and the homology of the original.
#[test]
fn test_barycentric_subdivision_keeps_the_betti_numbers() {
    for &(name, word, over_q, over_f2) in WORD_SPACES {
        // Six triangles replace each one, so the longer words run to several hundred cells.
        if word.len() > 2 {
            continue;
        }
        let mut facets = disc_on_word(word);
        facets.iter_mut().for_each(|f| f.sort_unstable());
        let cx = complex(name, &facets);
        let mut names = BTreeMap::new();
        let fine: Facets = facets.iter().flat_map(|f| flags(f, &mut names)).collect();
        let fine = complex(name, &fine);
        let total: usize = (0..=2).map(|k| cx.num_cells(k)).sum();
        assert_eq!(fine.num_cells(0), total, "{name}");
        assert_eq!(fine.num_cells(2), 6 * cx.num_cells(2), "{name}");
        assert_eq!(both(&fine), (over_q.to_vec(), over_f2.to_vec()), "{name}");
    }
}

// ---------------------------------------------------------------- unions, cones and suspensions

/// Homology is additive over a disjoint union, and reduced homology over a wedge.
#[test]
fn test_disjoint_union_and_wedge_are_additive() {
    for &(left, lw, lq, l2) in &WORD_SPACES[..3] {
        for &(right, rw, rq, r2) in &WORD_SPACES[2..5] {
            let shifted = |keep_base: bool| -> Facets {
                let mut all = disc_on_word(lw);
                all.extend(disc_on_word(rw).into_iter().map(|f| {
                    f.into_iter()
                        .map(|v| if keep_base && v == 0 { 0 } else { v + 100 })
                        .collect::<Vec<_>>()
                }));
                all
            };
            let sum = |a: &[usize], b: &[usize], shared: usize| {
                vec![a[0] + b[0] - shared, a[1] + b[1], a[2] + b[2]]
            };
            let disjoint = complex("disjoint union", &shifted(false));
            assert_eq!(
                both(&disjoint),
                (sum(lq, rq, 0), sum(l2, r2, 0)),
                "{left} ⊔ {right}"
            );
            let wedge = complex("wedge", &shifted(true));
            assert_eq!(
                both(&wedge),
                (sum(lq, rq, 1), sum(l2, r2, 1)),
                "{left} ∨ {right}"
            );
        }
    }
}

/// Every facet joined to each apex: a cone for one apex, the suspension for two.
fn join(facets: &Facets, apexes: &[usize]) -> Facets {
    facets
        .iter()
        .flat_map(|f| {
            apexes.iter().map(move |&a| {
                let mut g = f.clone();
                g.push(a);
                g
            })
        })
        .collect()
}

/// A cone is contractible, and a suspension moves reduced homology up one grade.
#[test]
fn test_cones_are_contractible_and_suspensions_shift_the_grade() {
    for &(name, word, over_q, over_f2) in &WORD_SPACES[..5] {
        let base = disc_on_word(word);
        let cone = complex("cone", &join(&base, &[100]));
        assert_eq!(
            both(&cone),
            (vec![1, 0, 0, 0], vec![1, 0, 0, 0]),
            "cone over the {name}"
        );
        let suspension = complex("suspension", &join(&base, &[100, 101]));
        let shifted = |b: &[usize]| vec![1, b[0] - 1, b[1], b[2]];
        assert_eq!(
            both(&suspension),
            (shifted(over_q), shifted(over_f2)),
            "suspension of the {name}"
        );
    }
}

// ------------------------------------------------------------------------------------- products

/// The product complex: `∂(a ⊗ b) = ∂a ⊗ b + (−1)^{|a|} a ⊗ ∂b`.
fn tensor(a: &impl ChainComplex, b: &impl ChainComplex) -> MatrixComplex {
    let top = a.max_dim() + b.max_dim();
    // The first index of the block `C_p(a) ⊗ C_{n−p}(b)` within grade `n`.
    let start = |n: usize, p: usize| -> usize {
        (0..p.min(n + 1))
            .map(|q| a.num_cells(q) * b.num_cells(n - q))
            .sum()
    };
    let cells: Vec<usize> = (0..=top).map(|n| start(n, n + 1)).collect();
    let mut boundaries: Vec<Triplets> = vec![Vec::new(); top + 1];
    for p in 0..=a.max_dim() {
        for q in 0..=b.max_dim() {
            let n = p + q;
            let width = b.num_cells(q);
            for (r, c, v) in entries(&a.boundary_matrix(p)) {
                for j in 0..width {
                    let row = start(n - 1, p - 1) + r * width + j;
                    boundaries[n].push((row, start(n, p) + c * width + j, v));
                }
            }
            let sign = if p % 2 == 0 { 1 } else { -1 };
            for (r, c, v) in entries(&b.boundary_matrix(q)) {
                for i in 0..a.num_cells(p) {
                    let row = start(n - 1, p) + i * b.num_cells(q - 1) + r;
                    boundaries[n].push((row, start(n, p) + i * width + c, sign * v));
                }
            }
        }
    }
    MatrixComplex { cells, boundaries }
}

/// Over a field the Betti numbers of a product are the convolution of the factors' (Künneth).
#[test]
fn test_products_satisfy_the_kunneth_formula() {
    let circle = SimplicialFixture::new("circle", &[&[0, 1], &[1, 2], &[0, 2]]);
    let plane = SimplicialFixture::new(
        "projective plane on six vertices",
        &[
            &[1, 2, 3],
            &[1, 3, 4],
            &[1, 4, 5],
            &[1, 5, 6],
            &[1, 2, 6],
            &[2, 3, 5],
            &[3, 4, 6],
            &[2, 4, 5],
            &[3, 5, 6],
            &[2, 4, 6],
        ],
    );

    let torus = tensor(&circle, &circle);
    assert_chain_condition(&torus, "S¹ × S¹");
    assert_eq!(both(&torus), (vec![1, 2, 1], vec![1, 2, 1]), "S¹ × S¹");

    let torus_3 = tensor(&torus, &circle);
    assert_chain_condition(&torus_3, "T³");
    assert_eq!(both(&torus_3), (vec![1, 3, 3, 1], vec![1, 3, 3, 1]), "T³");

    // (1)(1 + t) over ℚ, and (1 + t + t²)(1 + t) over 𝔽₂.
    let mixed = tensor(&plane, &circle);
    assert_chain_condition(&mixed, "ℝP² × S¹");
    assert_eq!(
        both(&mixed),
        (vec![1, 1, 0, 0], vec![1, 2, 2, 1]),
        "ℝP² × S¹"
    );
}

/// `(1 + t + t²)² = 1 + 2t + 3t² + 2t³ + t⁴` over 𝔽₂, on 961 cells.
#[test]
#[cfg_attr(miri, ignore)]
fn test_the_square_of_the_projective_plane_satisfies_the_kunneth_formula() {
    let plane = complex("projective plane", &disc_on_word(&[1, 1]));
    let square = tensor(&plane, &plane);
    assert_eq!(betti(&square, HomologyField::Gf2), vec![1, 2, 3, 2, 1]);
}

// ---------------------------------------------------------------------------- degenerate grades

/// The complex with no cells has no homology and `χ = 0`.
#[test]
fn test_the_empty_complex_has_no_homology() {
    let empty = SimplicialFixture::new("empty", &[]);
    assert_eq!(empty.num_cells(0), 0);
    assert_eq!(empty.max_dim(), 0);
    assert_eq!(empty.euler_characteristic(), 0);
    assert_eq!(both(&empty), (vec![0], vec![0]));
    assert_eq!(empty.boundary_matrix(0).shape(), (0, 0));
    let classes = empty.homology_representatives::<u64>(0).expect("no cells");
    assert!(classes.is_empty());
}

/// The `n`-sphere with one 0-cell and one `n`-cell leaves every grade in between empty.
#[test]
fn test_empty_grades_in_the_middle_are_carried() {
    for n in [2usize, 3, 5] {
        let mut cells = vec![0; n + 1];
        cells[0] = 1;
        cells[n] = 1;
        let expected = cells.clone();
        let sphere = MatrixComplex {
            cells,
            boundaries: Vec::new(),
        };
        assert_eq!(both(&sphere), (expected.clone(), expected.clone()), "S^{n}");
        assert_eq!(
            sphere.euler_characteristic(),
            if n % 2 == 0 { 2 } else { 0 },
            "S^{n}"
        );
        for (k, &want) in expected.iter().enumerate() {
            let classes = sphere.homology_representatives::<u64>(k).expect("in range");
            assert_eq!(classes.len(), want, "S^{n}: H_{k}");
            let dual = sphere
                .cohomology_representatives::<u64>(k)
                .expect("in range");
            assert_eq!(dual.len(), want, "S^{n}: H^{k}");
        }
    }
}

/// `n` isolated points carry `n` components and nothing above them.
#[test]
fn test_isolated_points_are_counted_by_the_zeroth_betti_number() {
    let points = SimplicialFixture::new("points", &[&[0], &[3], &[5], &[9]]);
    assert_eq!(both(&points), (vec![4], vec![4]));
}

// -------------------------------------------------------------- a complex over one field only

/// The Steane code: `H_X = H_Z` is the parity check of the [7,4] Hamming code.
///
/// `H_X H_Zᵀ` has even, non-zero entries, so the chain condition holds over 𝔽₂ and fails over ℤ.
/// The code is [[7, 1, 3]]: `β₁ = 1`, and the lightest cycle that is no boundary has weight 3.
#[test]
fn test_the_steane_code_has_one_logical_qubit_of_distance_three() {
    let checks: Triplets = (0..3)
        .flat_map(|r| (0..7).map(move |c| (r, c)))
        .filter(|&(r, c)| ((c + 1) >> r) & 1 == 1)
        .map(|(r, c)| (r, c, 1))
        .collect();
    let transposed: Triplets = checks.iter().map(|&(r, c, v)| (c, r, v)).collect();
    let code = MatrixComplex {
        cells: vec![3, 7, 3],
        boundaries: vec![Vec::new(), checks, transposed],
    };
    assert_eq!(betti(&code, HomologyField::Gf2), vec![0, 1, 0]);

    let classes = code.homology_representatives::<u8>(1).expect("in range");
    assert_eq!(classes.len(), 1);
    let d2 = code.boundary_matrix(2);
    let stabilizer = |j: usize| {
        let support: Vec<usize> = (0..7)
            .filter(|&i| d2.get(i, j).expect("in range") != 0)
            .collect();
        Gf2Chain::<u8>::from_support(7, 1, &support).expect("in range")
    };
    let lightest = (0..8usize)
        .map(|mask| {
            (0..3)
                .filter(|j| mask >> j & 1 == 1)
                .try_fold(classes[0].clone(), |acc, j| acc.add(&stabilizer(j)))
                .expect("one chain group")
                .weight()
        })
        .min();
    assert_eq!(lightest, Some(3));
}

// ------------------------------------------------------------------------------------- overflow

/// `∂₁` is the 32 × 32 Sylvester–Hadamard matrix: entries `±1` and determinant `±2⁸⁰`.
///
/// The last pivot of a fraction-free elimination is the determinant, which no `i64` holds.
fn hadamard() -> MatrixComplex {
    let d1: Triplets = (0..32usize)
        .flat_map(|r| (0..32usize).map(move |c| (r, c)))
        .map(|(r, c)| (r, c, if (r & c).count_ones() % 2 == 0 { 1 } else { -1 }))
        .collect();
    MatrixComplex {
        cells: vec![32, 32],
        boundaries: vec![Vec::new(), d1],
    }
}

/// An overflow is reported whether it arises in `∂ₖ` or in `∂ₖ₊₁`, and 𝔽₂ has none to report.
#[test]
fn test_an_overflowing_rank_is_reported_at_both_grades_that_read_it() {
    let cx = hadamard();
    for k in [0usize, 1] {
        assert_eq!(
            cx.betti_number_over(k, HomologyField::Rational),
            Err(HomologyError::from(
                deep_causality_linear::LinearError::Overflow("exact integer rank")
            )),
            "grade {k}"
        );
        // Mod 2 every entry is one, so the rank is one.
        assert_eq!(cx.betti_number_over(k, HomologyField::Gf2), Ok(31));
    }
}

#[test]
#[should_panic(expected = "exact rank over the rationals failed at grade 1")]
fn test_the_infallible_betti_number_panics_on_overflow() {
    hadamard().betti_number(1);
}

/// A complex whose own `betti_number_over` fails with the other error variant.
struct Refusing;

impl ChainComplex for Refusing {
    fn num_cells(&self, _k: usize) -> usize {
        0
    }

    fn max_dim(&self) -> usize {
        0
    }

    fn boundary_matrix(&self, _k: usize) -> Cow<'_, CsrMatrix<i8>> {
        Cow::Owned(CsrMatrix::zero(0, 0))
    }

    fn coboundary_matrix(&self, _k: usize) -> Cow<'_, CsrMatrix<i8>> {
        Cow::Owned(CsrMatrix::zero(0, 0))
    }

    fn betti_number_over(&self, _k: usize, _f: HomologyField) -> Result<usize, HomologyError> {
        Err(HomologyError::ChainGroupMismatch("refused"))
    }
}

#[test]
#[should_panic(expected = "Betti number at grade 4 failed: Chain group mismatch: refused")]
fn test_the_infallible_betti_number_names_any_other_failure() {
    Refusing.betti_number(4);
}
