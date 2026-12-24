/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Every `CsrMatrix` operation against a dense oracle, with the CSR invariants checked on each
//! result.
//!
//! The oracle is a `Vec<Vec<i64>>` filled directly from the triplets and combined with textbook
//! index loops. It shares no code with the crate. The entries are small integers, so every
//! comparison is exact.
//!
//! The fixtures cover square, wide and tall shapes, `1xn`, `nx1`, the three shapes that hold
//! nothing, an empty row, an empty column and a full row. Entries are drawn from `-3..=3`, so sums
//! and products cancel often.

use deep_causality_linear::{
    CsrMatrix, LinearError, MatrixBuild, MatrixView, csr_i8_to_dense_i64, csr_to_dense,
    dense_to_csr,
};
use deep_causality_num::{One, Zero};

type Triplets = Vec<(usize, usize, i64)>;
type Grid = Vec<Vec<i64>>;

const SHAPES: [(usize, usize); 10] = [
    (0, 0),
    (0, 3),
    (3, 0),
    (1, 1),
    (1, 5),
    (5, 1),
    (3, 4),
    (4, 3),
    (4, 4),
    (3, 7),
];

/// A linear congruential generator, so that every run sees the same fixtures.
struct Lcg(u64);

impl Lcg {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) as usize) % n
    }

    fn entry(&mut self) -> i64 {
        self.below(7) as i64 - 3
    }
}

/// Unsorted triplets with repeated positions and explicit zeros.
///
/// From three rows and three columns up, row 1 and column 1 stay empty and row 2 is written at
/// every other column.
fn triplets(rows: usize, cols: usize, seed: u64) -> Triplets {
    let mut rng = Lcg(seed);
    let mut out = Vec::new();
    if rows == 0 || cols == 0 {
        return out;
    }
    let banded = rows >= 3 && cols >= 3;
    for _ in 0..rows * cols {
        let (r, c, v) = (rng.below(rows), rng.below(cols), rng.entry());
        if !(banded && (r == 1 || c == 1 || r == 2)) {
            out.push((r, c, v));
        }
    }
    if banded {
        for c in (0..cols).rev().filter(|&c| c != 1) {
            out.push((2, c, c as i64 + 1));
        }
    }
    out
}

/// Two matrices per shape, each with its dense image.
fn fixtures() -> Vec<(CsrMatrix<i64>, CsrMatrix<i64>)> {
    SHAPES
        .iter()
        .flat_map(|&(r, c)| (1..=6u64).map(move |s| (sparse(r, c, s), sparse(r, c, s + 100))))
        .chain([(full_row(), full_row())])
        .collect()
}

fn sparse(rows: usize, cols: usize, seed: u64) -> CsrMatrix<i64> {
    CsrMatrix::from_triplets(rows, cols, &triplets(rows, cols, seed))
        .expect("the positions are drawn inside the shape")
}

/// `3x4` with row 1 full and the other two empty.
fn full_row() -> CsrMatrix<i64> {
    CsrMatrix::from_triplets(3, 4, &[(1, 3, 4), (1, 0, 1), (1, 2, -3), (1, 1, 2)])
        .expect("the positions are inside the shape")
}

/// The dense image of a triplet list: repeated positions add up.
fn grid_of(rows: usize, cols: usize, t: &[(usize, usize, i64)]) -> Grid {
    let mut g = vec![vec![0; cols]; rows];
    for &(r, c, v) in t {
        g[r][c] += v;
    }
    g
}

/// The dense image read straight off the three CSR arrays.
fn grid(m: &CsrMatrix<i64>) -> Grid {
    let (rows, cols) = m.shape();
    let mut g = vec![vec![0; cols]; rows];
    for (i, row) in g.iter_mut().enumerate() {
        for k in m.row_indices()[i]..m.row_indices()[i + 1] {
            row[m.col_indices()[k]] = m.values()[k];
        }
    }
    g
}

fn zip_grids(a: &Grid, b: &Grid, f: impl Fn(i64, i64) -> i64) -> Grid {
    a.iter()
        .zip(b)
        .map(|(x, y)| x.iter().zip(y).map(|(&p, &q)| f(p, q)).collect())
        .collect()
}

/// Checks the CSR invariants: `rows + 1` monotone row pointers running from zero to the stored
/// count, and strictly ascending in-range columns within each row.
fn assert_well_formed(m: &CsrMatrix<i64>, what: &str) {
    let (rows, cols) = m.shape();
    let ptr = m.row_indices();
    assert_eq!(ptr.len(), rows + 1, "{what}: rows + 1 pointers");
    assert_eq!(ptr[0], 0, "{what}: the first pointer");
    assert_eq!(ptr[rows], m.values().len(), "{what}: the last pointer");
    assert_eq!(
        m.col_indices().len(),
        m.values().len(),
        "{what}: one column per value"
    );
    for i in 0..rows {
        assert!(ptr[i] <= ptr[i + 1], "{what}: pointers fall at row {i}");
        let row = &m.col_indices()[ptr[i]..ptr[i + 1]];
        assert!(
            row.windows(2).all(|w| w[0] < w[1]),
            "{what}: row {i} is not strictly ascending: {row:?}"
        );
        assert!(
            row.iter().all(|&c| c < cols),
            "{what}: row {i} out of range"
        );
    }
}

/// Checks the invariants, that no zero is stored, and that the matrix is `want`.
fn assert_is(m: &CsrMatrix<i64>, shape: (usize, usize), want: &Grid, what: &str) {
    assert_eq!(m.shape(), shape, "{what}: shape");
    assert_well_formed(m, what);
    assert!(
        m.values().iter().all(|&v| v != 0),
        "{what}: a zero is stored"
    );
    assert_eq!(&grid(m), want, "{what}: entries");
}

// ---- construction and element writes ------------------------------------------------------------

#[test]
fn test_from_triplets_accumulates_an_unsorted_list_with_repeats() {
    for &(r, c) in &SHAPES {
        for seed in 1..=6 {
            let t = triplets(r, c, seed);
            let want = grid_of(r, c, &t);
            let built = CsrMatrix::from_triplets(r, c, &t).expect("in range");
            assert_is(&built, (r, c), &want, "from_triplets");

            let mut reversed = t.clone();
            reversed.reverse();
            assert_eq!(
                CsrMatrix::from_triplets(r, c, &reversed).expect("in range"),
                built,
                "the triplet order does not matter"
            );
            assert_eq!(
                CsrMatrix::from_triplets_with_zero(r, c, &t, 0).expect("in range"),
                built,
                "naming the scalar zero gives the plain constructor"
            );
        }
    }
}

#[test]
fn test_a_run_of_writes_leaves_the_last_value_at_each_position() {
    for &(r, c) in SHAPES.iter().filter(|s| s.0 * s.1 > 0) {
        let mut rng = Lcg(7);
        let mut m = sparse(r, c, 3);
        let mut want = grid(&m);
        for _ in 0..3 * r * c {
            let (i, j, v) = (rng.below(r), rng.below(c), rng.entry());
            m.set(i, j, v).expect("in range");
            want[i][j] = v;
            assert_is(&m, (r, c), &want, "set");
        }
    }
}

#[test]
fn test_a_write_outside_the_shape_is_refused_and_changes_nothing() {
    let mut m = sparse(3, 4, 1);
    let before = m.clone();
    for at in [(3, 0), (0, 4), (3, 4)] {
        assert_eq!(
            m.set(at.0, at.1, 9),
            Err(LinearError::IndexOutOfBounds(at, (3, 4)))
        );
        assert_eq!(
            m.get(at.0, at.1),
            Err(LinearError::IndexOutOfBounds(at, (3, 4)))
        );
    }
    assert_eq!(m, before);
}

#[test]
fn test_the_three_readers_agree_with_the_arrays() {
    for (a, _) in fixtures() {
        let (r, c) = a.shape();
        let g = grid(&a);
        for (i, row) in g.iter().enumerate() {
            for (j, &want) in row.iter().enumerate() {
                assert_eq!(a.get(i, j).expect("in range"), want);
                assert_eq!(a.get_value_at(i, j), want);
                assert_eq!(a.value_at_or(i, j, 0), want);
            }
        }
        assert_eq!(a.to_row_major().expect("small"), g.concat(), "{r}x{c}");
    }
}

#[test]
fn test_the_identity_constructors_agree_at_every_size() {
    for n in 0..5 {
        let want: Grid = (0..n)
            .map(|i| (0..n).map(|j| i64::from(i == j)).collect())
            .collect();
        let sized: CsrMatrix<i64> = CsrMatrix::one(n);
        assert_is(&sized, (n, n), &want, "one");
        assert_eq!(<CsrMatrix<i64> as MatrixBuild>::identity(n), sized);
        assert!(sized.is_one());
    }
}

// ---- entrywise arithmetic -----------------------------------------------------------------------

#[test]
fn test_every_addition_is_the_entrywise_sum() {
    for (a, b) in fixtures() {
        let want = zip_grids(&grid(&a), &grid(&b), |x, y| x + y);
        let s = a.add_matrix(&b).expect("same shape");
        assert_is(&s, a.shape(), &want, "add_matrix");
        assert_eq!(a.add(&b), s, "the merging form");
        assert_eq!(a.add_with_zero(&b, 0).expect("same shape"), s);
        assert_eq!(&a + &b, s, "the operator");
        assert_eq!(b.add(&a), s, "addition commutes");
    }
}

#[test]
fn test_every_subtraction_is_the_entrywise_difference() {
    for (a, b) in fixtures() {
        let want = zip_grids(&grid(&a), &grid(&b), |x, y| x - y);
        let d = &a - &b;
        assert_is(&d, a.shape(), &want, "the operator");
        assert_eq!(a.sub(&b), d, "the inherent form");
        assert_eq!(a.sub_matrix(&b).expect("same shape"), d);
        assert_eq!(&a + &(-&b), d, "a - b = a + (-b)");
        assert_eq!(b.sub(&a).neg(), d, "a - b = -(b - a)");
    }
}

/// `-1 - (-128) = 127` fits an `i8`, although `-(-128)` does not.
#[test]
fn test_the_subtraction_operators_reach_every_representable_difference() {
    let at = |v: i8| CsrMatrix::from_triplets(1, 2, &[(0, 1, v)]).expect("in range");
    let (a, b, want) = (at(-1), at(i8::MIN), at(i8::MAX));
    assert_eq!(a.sub_matrix(&b), Ok(want.clone()));
    assert_eq!(a.sub(&b), want);
    assert_eq!(&a - &b, want);
    assert_eq!(a.clone() - &b, want);
    assert_eq!(&a - b.clone(), want);
    assert_eq!(a.clone() - b.clone(), want);
    let mut x = a.clone();
    x -= &b;
    assert_eq!(x, want);
    let mut y = a;
    y -= b;
    assert_eq!(y, want);
}

#[test]
fn test_scaling_multiplies_each_entry_and_keeps_the_stored_pattern() {
    for (a, _) in fixtures() {
        for k in [-2i64, 0, 1, 5] {
            let want: Grid = grid(&a)
                .iter()
                .map(|r| r.iter().map(|v| v * k).collect())
                .collect();
            let scaled = a.scalar_mult(k);
            assert_well_formed(&scaled, "scalar_mult");
            assert_eq!(grid(&scaled), want);
            assert_eq!(scaled.col_indices(), a.col_indices(), "k = {k}");
            assert_eq!(scaled.row_indices(), a.row_indices(), "k = {k}");
            assert_eq!(a.scale(k), scaled);
            assert_eq!(a.clone() * k, scaled);
            let mut assigned = a.clone();
            assigned *= k;
            assert_eq!(assigned, scaled);
        }
    }
}

// ---- products -----------------------------------------------------------------------------------

#[test]
fn test_the_matrix_product_is_the_row_by_column_sum() {
    for &(m, k) in &SHAPES {
        for &(k2, n) in SHAPES.iter().filter(|s| s.0 == k) {
            for seed in 1..=6 {
                let (a, b) = (sparse(m, k, seed), sparse(k2, n, seed + 50));
                let (ga, gb) = (grid(&a), grid(&b));
                let want: Grid = (0..m)
                    .map(|i| {
                        (0..n)
                            .map(|j| (0..k).map(|l| ga[i][l] * gb[l][j]).sum())
                            .collect()
                    })
                    .collect();
                let p = a.mat_mult(&b).expect("the inner dimensions meet");
                assert_is(&p, (m, n), &want, "mat_mult");
                assert_eq!(a.mul(&b), p, "the inherent form");
                assert_eq!(&a * &b, p, "the borrowing operator");
                assert_eq!(a * b, p, "the owning operator");
            }
        }
    }
}

#[test]
fn test_a_product_entry_that_cancels_is_not_stored() {
    // [1 1; 0 2] * [1; -1] = [0; -2].
    let a = CsrMatrix::from_triplets(2, 2, &[(0, 0, 1i64), (0, 1, 1), (1, 1, 2)]).expect("ok");
    let b = CsrMatrix::from_triplets(2, 1, &[(0, 0, 1i64), (1, 0, -1)]).expect("ok");
    let p = a.mat_mult(&b).expect("the inner dimensions meet");
    assert_eq!(p.values(), &vec![-2]);
    assert_eq!(p.row_indices(), &vec![0, 0, 1]);
}

#[test]
fn test_the_product_associates_and_distributes_on_both_sides() {
    for seed in 1..=6 {
        let (a, a2) = (sparse(3, 4, seed), sparse(3, 4, seed + 10));
        let (b, b2) = (sparse(4, 3, seed + 20), sparse(4, 3, seed + 30));
        let c = sparse(3, 7, seed + 40);
        assert_eq!(&(&a * &b) * &c, &a * &(&b * &c), "(AB)C = A(BC)");
        assert_eq!(&a * &(&b + &b2), &(&a * &b) + &(&a * &b2), "A(B + B')");
        assert_eq!(&(&a + &a2) * &b, &(&a * &b) + &(&a2 * &b), "(A + A')B");
    }
}

#[test]
fn test_the_sized_identity_is_neutral_on_both_sides_of_a_rectangle() {
    for (a, _) in fixtures() {
        let (r, c) = a.shape();
        assert_eq!(&CsrMatrix::one(r) * &a, a, "I A = A at {r}x{c}");
        assert_eq!(&a * &CsrMatrix::one(c), a, "A I = A at {r}x{c}");
    }
}

#[test]
fn test_the_vector_product_is_the_product_with_a_one_column_matrix() {
    for (a, _) in fixtures() {
        let (r, c) = a.shape();
        let mut rng = Lcg(11);
        let x: Vec<i64> = (0..c).map(|_| rng.entry()).collect();
        let y: Vec<i64> = (0..c).map(|_| rng.entry()).collect();
        let g = grid(&a);
        let want: Vec<i64> = g
            .iter()
            .map(|row| row.iter().zip(&x).map(|(p, q)| p * q).sum())
            .collect();
        let ax = a.vec_mult(&x).expect("length c");
        assert_eq!(ax, want, "{r}x{c}");

        // Linearity: A(2x - 3y) = 2 Ax - 3 Ay.
        let mixed: Vec<i64> = x.iter().zip(&y).map(|(p, q)| 2 * p - 3 * q).collect();
        let ay = a.vec_mult(&y).expect("length c");
        let lin: Vec<i64> = ax.iter().zip(&ay).map(|(p, q)| 2 * p - 3 * q).collect();
        assert_eq!(a.vec_mult(&mixed).expect("length c"), lin);

        // Adjointness: <Ax, z> = <x, A^T z>.
        let z: Vec<i64> = (0..r).map(|_| rng.entry()).collect();
        let atz = a.transpose().vec_mult(&z).expect("length r");
        let left: i64 = ax.iter().zip(&z).map(|(p, q)| p * q).sum();
        let right: i64 = x.iter().zip(&atz).map(|(p, q)| p * q).sum();
        assert_eq!(left, right);
    }
}

#[test]
fn test_the_mixed_scalar_product_agrees_with_the_widened_integer_product() {
    for (a, _) in fixtures() {
        let c = a.shape().1;
        let x: Vec<i64> = (0..c as i64).map(|k| 2 * k - 5).collect();
        let xf: Vec<f64> = x.iter().map(|&v| v as f64).collect();
        let narrow = a.clone().map_values(|v| v as i8);
        let want: Vec<f64> = a
            .vec_mult(&x)
            .expect("length c")
            .iter()
            .map(|&v| v as f64)
            .collect();
        assert_eq!(narrow.vec_mult_real(&xf).expect("length c"), want);
        assert_eq!(csr_i8_to_dense_i64(&narrow).as_slice(), grid(&a).concat());
    }
}

// ---- transpose ----------------------------------------------------------------------------------

#[test]
fn test_the_transpose_exchanges_the_indices_and_is_an_involution() {
    for (a, b) in fixtures() {
        let (r, c) = a.shape();
        let g = grid(&a);
        let want: Grid = (0..c).map(|j| (0..r).map(|i| g[i][j]).collect()).collect();
        let t = a.transpose();
        assert_is(&t, (c, r), &want, "transpose");
        assert_eq!(t.transpose(), a);
        assert_eq!((&a + &b).transpose(), &t + &b.transpose());
    }
}

#[test]
fn test_the_transpose_of_a_product_reverses_the_factors() {
    for seed in 1..=6 {
        let (a, b) = (sparse(3, 4, seed), sparse(4, 3, seed + 20));
        assert_eq!((&a * &b).transpose(), &b.transpose() * &a.transpose());
        let (row, wide) = (sparse(1, 3, seed), sparse(3, 7, seed));
        assert_eq!(
            (&row * &wide).transpose(),
            &wide.transpose() * &row.transpose()
        );
    }
}

// ---- stored zeros -------------------------------------------------------------------------------

/// `[2 0 0; 0 0 3]` with zeros stored at (0, 1) and (1, 0).
fn with_stored_zeros() -> CsrMatrix<i64> {
    let ones = CsrMatrix::from_triplets(2, 3, &[(0, 0, 1i64), (0, 1, 5), (1, 0, 5), (1, 2, 1)])
        .expect("in range");
    let mut values = [2, 0, 0, 3].into_iter();
    ones.map_values(|_| values.next().expect("four stored entries"))
}

#[test]
fn test_an_operation_that_rebuilds_the_pattern_drops_stored_zeros() {
    let m = with_stored_zeros();
    assert_eq!(
        m.values(),
        &vec![2, 0, 0, 3],
        "the fixture stores two zeros"
    );
    let want = vec![vec![2, 0, 0], vec![0, 0, 3]];
    let empty: CsrMatrix<i64> = CsrMatrix::zero(2, 3);

    assert_is(&(&m + &empty), (2, 3), &want, "add on the left");
    assert_is(&(&empty + &m), (2, 3), &want, "add on the right");
    assert_is(&m.add(&empty), (2, 3), &want, "merge on the left");
    assert_is(&empty.add(&m), (2, 3), &want, "merge on the right");
    assert_is(&(&m - &empty), (2, 3), &want, "sub");
    assert_is(&(&m * &CsrMatrix::one(3)), (2, 3), &want, "mul");
    assert_is(&m.transpose().transpose(), (2, 3), &want, "transpose");
    assert_is(&dense_to_csr(&csr_to_dense(&m)), (2, 3), &want, "dense");
}

#[test]
fn test_the_predicates_read_values_and_not_the_stored_pattern() {
    let m = with_stored_zeros();
    assert!(m.scalar_mult(0).is_zero(), "every stored entry is a zero");
    assert!(!m.is_zero());

    let full = CsrMatrix::from_triplets(2, 2, &[(0, 0, 4i64), (0, 1, 4), (1, 0, 4), (1, 1, 4)])
        .expect("in range");
    let filled = |v: [i64; 4]| {
        let mut it = v.into_iter();
        full.clone()
            .map_values(|_| it.next().expect("four stored entries"))
    };
    assert!(
        filled([1, 0, 0, 1]).is_one(),
        "stored zeros off the diagonal"
    );
    assert!(
        !filled([1, 0, 0, 2]).is_one(),
        "a diagonal entry that is not one"
    );
    assert!(!filled([1, 0, 0, 0]).is_one(), "a zero on the diagonal");
    assert!(
        !filled([1, 0, 3, 1]).is_one(),
        "an entry below the diagonal"
    );
    assert!(
        !filled([1, 3, 0, 1]).is_one(),
        "an entry above the diagonal"
    );
}

// ---- shape mismatches ---------------------------------------------------------------------------

#[test]
fn test_each_fallible_operation_reports_the_two_shapes_in_order() {
    let (a, b) = (sparse(3, 4, 1), sparse(4, 3, 1));
    let shapes = LinearError::ShapeMismatch((3, 4), (4, 3));
    assert_eq!(a.add_matrix(&b), Err(shapes.clone()));
    assert_eq!(a.sub_matrix(&b), Err(shapes.clone()));
    assert_eq!(a.add_with_zero(&b, 0), Err(shapes));
    assert_eq!(
        a.mat_mult(&a),
        Err(LinearError::InnerDimensionMismatch(4, 3))
    );
    assert_eq!(
        a.vec_mult(&[1, 2, 3]),
        Err(LinearError::LengthMismatch(4, 3))
    );
}

#[test]
#[should_panic(expected = "shape mismatch in sub")]
fn test_the_subtraction_operator_panics_on_a_shape_mismatch() {
    let _ = &sparse(3, 4, 1) - &sparse(4, 3, 1);
}

#[test]
#[should_panic(expected = "dimension mismatch in mul")]
fn test_the_product_operator_panics_when_the_inner_dimensions_differ() {
    let _ = &sparse(3, 4, 1) * &sparse(3, 4, 1);
}
