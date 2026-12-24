/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Elimination, LU, the triangular solves and the inverse against algebraic laws.
//!
//! The determinant oracle is the Leibniz sum over permutations in `i128`, which shares nothing with
//! an elimination. Tolerances are multiples of `n·ε` relative to the magnitudes involved.

use core::fmt::Debug;
use deep_causality_algebra::{NormedScalar, Real, RealField};
use deep_causality_linear::{
    DenseMatrix, DenseVector, LinearError, LinearErrorEnum, Lu, MatrixView, determinant,
    image_basis, inverse, kernel_basis, matrix_norm_inf, rank, rank_stable, rref, rref_stable,
    solve, solve_lower, solve_upper, vector_norm_inf,
};
use deep_causality_num::{Float106, FromPrimitive};
use deep_causality_num_complex::Complex;
use deep_causality_num_rational::Rational;

trait Working: RealField + FromPrimitive + Debug {}
impl<T: RealField + FromPrimitive + Debug> Working for T {}

fn lift<T: Working>(x: f64) -> T {
    T::from_f64(x).expect("the fixture value is representable")
}

/// A reproducible generator of integers in `[-bound, bound]` (Knuth's MMIX constants).
struct Lcg(u64);

impl Lcg {
    fn int(&mut self, bound: i64) -> i64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) % (2 * bound as u64 + 1)) as i64 - bound
    }

    fn matrix(&mut self, len: usize, bound: i64) -> Vec<i64> {
        (0..len).map(|_| self.int(bound)).collect()
    }
}

fn floats(d: &[i64]) -> Vec<f64> {
    d.iter().map(|&x| x as f64).collect()
}

fn dense<T: Clone>(d: &[T], r: usize, c: usize) -> DenseMatrix<T> {
    DenseMatrix::from_vec(d.to_vec(), r, c).expect("the buffer matches the shape")
}

/// The determinant as the signed sum over permutations, by expansion along the first row.
fn leibniz(m: &[i64], n: usize) -> i128 {
    if n == 0 {
        return 1;
    }
    (0..n)
        .map(|c| {
            let minor: Vec<i64> = (n..n * n).filter(|t| t % n != c).map(|t| m[t]).collect();
            let sign = if c % 2 == 0 { 1 } else { -1 };
            sign * m[c] as i128 * leibniz(&minor, n - 1)
        })
        .sum()
}

fn product(a: &[i64], b: &[i64], m: usize, k: usize, n: usize) -> Vec<i64> {
    (0..m * n)
        .map(|t| (0..k).map(|s| a[(t / n) * k + s] * b[s * n + t % n]).sum())
        .collect()
}

// =============================================================================
// Determinants
// =============================================================================

#[test]
fn test_both_float_determinants_equal_the_permutation_sum() {
    let mut rng = Lcg(0x501E_0001);
    let mut non_zero = 0;
    for n in 1..=6usize {
        for _ in 0..40 {
            let mut d = rng.matrix(n * n, 5);
            if n > 1 {
                d[0] = 0;
            }
            let want = leibniz(&d, n) as f64;
            let m = dense(&floats(&d), n, n);
            let got = determinant(&m).expect("square");
            assert!((got - want).abs() < 1e-9, "{n}: {got} against {want}");
            match Lu::factor(&m) {
                Ok(lu) => {
                    assert!((lu.determinant() - want).abs() < 1e-9, "{n}: LU, {want}");
                    non_zero += 1;
                }
                Err(e) => {
                    assert!(matches!(e, LinearError(LinearErrorEnum::Singular { .. })));
                    assert_eq!(want, 0.0, "a non-singular matrix was refused");
                }
            }
        }
    }
    assert!(non_zero > 200, "only {non_zero} non-singular draws");
}

#[test]
fn test_the_determinant_of_a_product_and_of_a_transpose() {
    let mut rng = Lcg(0x501E_0002);
    for n in [3usize, 4, 5] {
        for _ in 0..20 {
            let (a, b) = (rng.matrix(n * n, 4), rng.matrix(n * n, 4));
            let det = |d: &[i64]| determinant(&dense(&floats(d), n, n)).expect("square");
            let transpose: Vec<i64> = (0..n * n).map(|t| a[(t % n) * n + t / n]).collect();
            let want = det(&a) * det(&b);
            let got = det(&product(&a, &b, n, n, n));
            assert!((got - want).abs() <= 1e-10 * (1.0 + want.abs()));
            assert!((det(&transpose) - det(&a)).abs() < 1e-9);
        }
    }
}

// =============================================================================
// Solve and inverse
// =============================================================================

/// `‖b − A x‖ ≤ 64 n ε ‖A‖ ‖x‖`, the backward-stability bound of LU with partial pivoting.
fn assert_residual<T>(a: &DenseMatrix<T>, x: &DenseVector<T>, b: &[T], what: &str)
where
    T: NormedScalar<Real: Debug> + Debug,
{
    let n = b.len();
    let residual: Vec<T> = (0..n)
        .map(|i| {
            (0..n).fold(b[i], |acc, j| {
                acc - a.get(i, j).expect("in range") * x.as_slice()[j]
            })
        })
        .collect();
    let eps = (0..64 * n).fold(T::Real::epsilon(), |acc, _| acc + T::Real::epsilon());
    let bound = eps * matrix_norm_inf(a).expect("a norm") * vector_norm_inf(x.as_slice());
    let got = vector_norm_inf(&residual);
    assert!(got <= bound, "{what}: residual {got:?} above {bound:?}");
}

fn check_solves<T: Working + NormedScalar<Real = T>>(scales: &[i32]) {
    let mut rng = Lcg(0x501E_0003);
    for n in [1usize, 3, 4, 7, 10] {
        let mut d = rng.matrix(n * n, 9);
        if n > 1 {
            d[0] = 0;
        }
        // Rows graded over six decades, so magnitude pivoting has something to choose between.
        let entries: Vec<f64> = d
            .iter()
            .enumerate()
            .map(|(t, &x)| x as f64 * 10f64.powi(-((t / n % 4) as i32) * 2))
            .collect();
        let rhs: Vec<T> = rng.matrix(n, 9).iter().map(|&x| lift(x as f64)).collect();
        for &k in scales {
            let p = lift::<T>(2f64.powi(k));
            let a: Vec<T> = entries.iter().map(|&x| lift::<T>(x) * p).collect();
            let a = dense(&a, n, n);
            let x = solve(&a, &DenseVector::from_vec(rhs.clone())).expect("non-singular");
            assert_residual(&a, &x, &rhs, &format!("order {n} at 2^{k}"));
        }
    }
}

#[test]
fn test_the_residual_of_a_solve_at_three_precisions() {
    check_solves::<f32>(&[0, 70, -70]);
    check_solves::<f64>(&[0, 600, -600]);
    check_solves::<Float106>(&[0, 400, -400]);
}

/// A candidate pivot whose square underflows is still a pivot, and one whose square overflows is
/// still ranked against the others.
#[test]
fn test_the_pivot_search_ranks_moduli_and_not_their_squares() {
    let tiny = 1e-170;
    let a = dense(&[0.0, tiny, tiny, 0.0], 2, 2);
    let x = solve(&a, &DenseVector::from_vec(vec![2.0 * tiny, 3.0 * tiny])).expect("non-singular");
    assert_eq!(x.as_slice(), &[3.0, 2.0]);

    let huge = dense(&[1e200, 1e250, 1e250, 1e200], 2, 2);
    assert_eq!(
        Lu::factor(&huge).expect("non-singular").permutation(),
        [1, 0]
    );
}

#[test]
fn test_a_complex_system_satisfies_the_residual_bound() {
    let mut rng = Lcg(0x501E_0004);
    for n in [3usize, 6] {
        let mut draw = |len: usize| -> Vec<Complex<f64>> {
            (0..len)
                .map(|_| Complex::new(rng.int(9) as f64, rng.int(9) as f64))
                .collect()
        };
        let (a, b) = (dense(&draw(n * n), n, n), draw(n));
        let x = solve(&a, &DenseVector::from_vec(b.clone())).expect("non-singular");
        assert_residual(&a, &x, &b, "complex");
    }
}

#[test]
fn test_the_inverse_is_an_inverse_on_both_sides() {
    let mut rng = Lcg(0x501E_0005);
    for n in [3usize, 4, 6] {
        let mut d = rng.matrix(n * n, 9);
        d[0] = 0;
        let a = floats(&d);
        let inv = inverse(&dense(&a, n, n)).expect("non-singular");
        let inv = inv.as_slice();
        for (left, right) in [(&a[..], inv), (inv, &a[..])] {
            for t in 0..n * n {
                let got: f64 = (0..n)
                    .map(|s| left[(t / n) * n + s] * right[s * n + t % n])
                    .sum();
                let want = if t / n == t % n { 1.0 } else { 0.0 };
                assert!((got - want).abs() < 1e-12, "{n}: entry {t} was {got}");
            }
        }
    }
}

/// The permutation says which row of `A` each row of `L U` is, so applying the factorisation to the
/// columns of `A` gives the columns of the identity only if it is applied to the right-hand side
/// in that order. A cyclic shift needs two swaps and is not its own inverse.
#[test]
fn test_a_permutation_that_is_not_an_involution_is_applied_in_the_right_direction() {
    // Row `i` of `A` is `2 e_{i+1 mod 3}`, so `A x = b` gives `x = (b₂, b₀, b₁)/2`.
    let a = dense(&[0.0, 2.0, 0.0, 0.0, 0.0, 2.0, 2.0, 0.0, 0.0], 3, 3);
    let lu = Lu::factor(&a).expect("non-singular");
    assert_eq!(lu.permutation(), [2, 0, 1]);
    assert_eq!(lu.determinant(), 8.0);
    let x = lu
        .apply(&DenseVector::from_vec(vec![2.0, 4.0, 6.0]))
        .expect("matching length");
    assert_eq!(x.as_slice(), &[3.0, 1.0, 2.0]);
}

#[test]
fn test_a_singular_matrix_names_the_column_without_a_pivot() {
    // Column 1 is twice column 0, so elimination leaves it empty below the first row.
    let a = dense(&[1.0, 2.0, 5.0, 2.0, 4.0, 1.0, 4.0, 8.0, 3.0], 3, 3);
    assert!(matches!(
        Lu::factor(&a),
        Err(LinearError(LinearErrorEnum::Singular { at_column: 1 }))
    ));
}

// =============================================================================
// Triangular systems
// =============================================================================

#[test]
fn test_the_triangular_solves_agree_with_a_known_solution_at_three_precisions() {
    fn check<T: Working + NormedScalar<Real = T>>() {
        let n = 5usize;
        let mut rng = Lcg(0x501E_0006);
        let d = rng.matrix(n * n, 9);
        let x: Vec<i64> = vec![3, -1, 4, -5, 2];
        for lower in [true, false] {
            let t: Vec<i64> = (0..n * n)
                .map(|t| match (t / n).cmp(&(t % n)) {
                    core::cmp::Ordering::Equal => 2 + (t % n) as i64,
                    core::cmp::Ordering::Greater if lower => d[t],
                    core::cmp::Ordering::Less if !lower => d[t],
                    _ => 0,
                })
                .collect();
            let up = |v: &[i64]| -> Vec<T> { v.iter().map(|&x| lift(x as f64)).collect() };
            let a = dense(&up(&t), n, n);
            let b = DenseVector::from_vec(up(&product(&t, &x, n, n, 1)));
            let got = if lower {
                solve_lower(&a, &b)
            } else {
                solve_upper(&a, &b)
            }
            .expect("a non-singular triangle");
            // The integers involved are exact, and so is each quotient.
            assert_eq!(got.as_slice(), &up(&x)[..], "lower = {lower}");
        }
    }
    check::<f32>();
    check::<f64>();
    check::<Float106>();
}

#[test]
fn test_each_triangular_solve_refuses_the_other_triangle_and_a_zero_diagonal() {
    let b = DenseVector::from_vec(vec![1.0, 1.0, 1.0]);
    let below = dense(&[1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 7.0, 1.0], 3, 3);
    let above = dense(&[1.0, 0.0, 0.0, 0.0, 1.0, 7.0, 0.0, 0.0, 1.0], 3, 3);
    assert!(solve_lower(&below, &b).is_ok() && solve_upper(&above, &b).is_ok());
    assert!(matches!(
        solve_upper(&below, &b),
        Err(LinearError(LinearErrorEnum::WrongTriangle { at: (2, 1) }))
    ));
    assert!(matches!(
        solve_lower(&above, &b),
        Err(LinearError(LinearErrorEnum::WrongTriangle { at: (1, 2) }))
    ));
    let hole = dense(&[1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0], 3, 3);
    for r in [solve_lower(&hole, &b), solve_upper(&hole, &b)] {
        assert!(matches!(
            r,
            Err(LinearError(LinearErrorEnum::ZeroDiagonal { at_index: 1 }))
        ));
    }
}

// =============================================================================
// Rank, echelon form, kernel and image
// =============================================================================

fn rationals(d: &[i64]) -> Vec<Rational<i128>> {
    d.iter().map(|&x| Rational::new(x as i128, 1)).collect()
}

/// `L R` with `L` of full column rank and `R` of full row rank has rank `r`.
fn of_rank(rng: &mut Lcg, m: usize, n: usize, r: usize) -> Vec<i64> {
    let mut l = rng.matrix(m * r, 3);
    let mut u = rng.matrix(r * n, 3);
    // Unit triangles, held away from the leading rows and columns so pivots are off the diagonal.
    for i in 0..r {
        for j in 0..r {
            let unit = i64::from(i == j);
            if j >= i {
                l[(m - r + i) * r + j] = unit;
            }
            if j <= i {
                u[i * n + n - r + j] = unit;
            }
        }
    }
    product(&l, &u, m, r, n)
}

#[test]
fn test_rank_kernel_and_image_of_matrices_of_known_rank() {
    let mut rng = Lcg(0x501E_0007);
    for (m, n) in [(5usize, 5usize), (6, 3), (3, 6), (4, 7)] {
        for r in 0..=m.min(n) {
            let d = of_rank(&mut rng, m, n, r);
            let a = dense(&rationals(&d), m, n);
            assert_eq!(rank(&a).expect("rank"), r, "{m}x{n}");
            assert_eq!(rank_stable(&dense(&floats(&d), m, n)).expect("rank"), r);

            let kernel: DenseMatrix<Rational<i128>> = kernel_basis(&a).expect("kernel");
            assert_eq!(kernel.shape(), (n, n - r));
            let zero = Rational::new(0i128, 1);
            for k in 0..n - r {
                for i in 0..m {
                    let acc = (0..n).fold(zero, |acc, j| {
                        acc + a.get(i, j).expect("in range") * kernel.get(j, k).expect("in range")
                    });
                    assert_eq!(acc, zero, "{m}x{n} rank {r}: A n at row {i}");
                }
            }
            assert_eq!(
                rank(&kernel).expect("rank"),
                n - r,
                "the basis is independent"
            );

            // The image basis spans the columns: appending them to it adds no rank.
            let image: DenseMatrix<Rational<i128>> = image_basis(&a).expect("image");
            assert_eq!(image.shape(), (m, r));
            assert_eq!(rank(&image).expect("rank"), r);
            let mut joined = Vec::new();
            for i in 0..m {
                joined.extend_from_slice(&image.as_slice()[i * r..(i + 1) * r]);
                joined.extend_from_slice(&a.as_slice()[i * n..(i + 1) * n]);
            }
            assert_eq!(rank(&dense(&joined, m, r + n)).expect("rank"), r);
        }
    }
}

/// The reduced echelon form is unique, so it does not change when rows are recombined, and the two
/// pivot rules reach the same matrix.
#[test]
fn test_the_reduced_echelon_form_is_an_invariant_of_the_row_space() {
    let mut rng = Lcg(0x501E_0008);
    for r in [2usize, 3, 4] {
        let (m, n) = (4usize, 6usize);
        let d = of_rank(&mut rng, m, n, r);
        // A unit lower times a unit upper triangle: determinant one, and dense.
        let s = product(
            &[1, 0, 0, 0, 2, 1, 0, 0, -1, 3, 1, 0, 1, 1, -2, 1],
            &[1, 1, 0, 2, 0, 1, -1, 1, 0, 0, 1, 3, 0, 0, 0, 1],
            4,
            4,
            4,
        );
        let mut plain = dense(&rationals(&d), m, n);
        let mut mixed = dense(&rationals(&product(&s, &d, 4, 4, n)), m, n);
        let mut stable = dense(&floats(&d), m, n);
        let reduced = rref(&mut plain).expect("rref");
        assert_eq!(reduced, rref(&mut mixed).expect("rref"));
        assert_eq!(plain, mixed);
        assert_eq!(reduced, rref_stable(&mut stable).expect("rref"));
        assert_eq!(reduced.rank(), r);
        for (row, &col) in reduced.pivot_columns().iter().enumerate() {
            for j in 0..n {
                let e = plain.get(row, j).expect("in range");
                let want = Rational::new(i128::from(j == col), 1);
                if j <= col || reduced.pivot_columns().contains(&j) {
                    assert_eq!(e, want, "row {row}, column {j}");
                }
            }
        }
        for (x, y) in stable.as_slice().iter().zip(plain.as_slice()) {
            let y = *y.numer() as f64 / *y.denom() as f64;
            assert!((x - y).abs() < 1e-10, "{x} against {y}");
        }
    }
}

/// The numerical rank is invariant under scaling the matrix, at every magnitude its entries have.
#[test]
fn test_the_stable_rank_does_not_depend_on_the_scale() {
    fn check<T: Working + NormedScalar<Real = T>>(scales: &[i32]) {
        // Rank two: the third row is the sum of the first two.
        let d = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 5.0, 7.0, 9.0];
        for &k in scales {
            let p = lift::<T>(2f64.powi(k));
            let at: Vec<T> = d.iter().map(|&x| lift::<T>(x) * p).collect();
            assert_eq!(rank_stable(&dense(&at, 3, 3)).expect("rank"), 2, "2^{k}");
            let identity: Vec<T> = (0..9)
                .map(|t| if t % 4 == 0 { p } else { T::zero() })
                .collect();
            assert_eq!(
                rank_stable(&dense(&identity, 3, 3)).expect("rank"),
                3,
                "2^{k}"
            );
        }
    }
    check::<f32>(&[0, 100, -70, -100]);
    check::<f64>(&[0, 1000, -600, -900]);
}

/// The floor is `max|aᵢⱼ| · ε · max(rows, cols)`: a pivot on either side of it.
#[test]
fn test_the_noise_floor_is_epsilon_times_the_larger_dimension() {
    for (rows, cols) in [(2usize, 5usize), (5, 2)] {
        for (factor, want) in [(4.5, 1usize), (5.5, 2)] {
            let mut d = vec![0.0; rows * cols];
            d[0] = 8.0;
            d[cols + 1] = 8.0 * factor * f64::EPSILON;
            assert_eq!(
                rank_stable(&dense(&d, rows, cols)).expect("rank"),
                want,
                "{rows}x{cols} at {factor}ε"
            );
        }
    }
}
