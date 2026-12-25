/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Cholesky and the least-squares solve built on it.
//!
//! The reference values are computed independently — the 3x3 factor by NumPy's `linalg.cholesky`,
//! the regression by `linalg.lstsq` — rather than by this crate.

use deep_causality_algebra::ConjugateScalar;
use deep_causality_linear::{
    DenseMatrix, DenseVector, LinearError, LinearErrorEnum, MatrixView, cholesky,
    solve_least_squares,
};
use deep_causality_num_complex::Complex;

fn m(d: Vec<f64>, n: usize) -> DenseMatrix<f64> {
    DenseMatrix::from_vec(d, n, n).unwrap()
}

#[test]
fn test_the_factor_of_a_known_matrix() {
    // [[4, 12, -16], [12, 37, -43], [-16, -43, 98]] factors as
    // L = [[2, 0, 0], [6, 1, 0], [-8, 5, 3]].
    let a = m(
        vec![4.0, 12.0, -16.0, 12.0, 37.0, -43.0, -16.0, -43.0, 98.0],
        3,
    );
    let l = cholesky(&a).expect("symmetric positive definite");
    let expected = [2.0, 0.0, 0.0, 6.0, 1.0, 0.0, -8.0, 5.0, 3.0];
    for i in 0..3 {
        for j in 0..3 {
            assert!(
                (l.get(i, j).unwrap() - expected[i * 3 + j]).abs() < 1e-12,
                "at ({i}, {j}): {} vs {}",
                l.get(i, j).unwrap(),
                expected[i * 3 + j]
            );
        }
    }
}

#[test]
fn test_the_factor_reconstructs_the_input() {
    let data = vec![4.0, 12.0, -16.0, 12.0, 37.0, -43.0, -16.0, -43.0, 98.0];
    let a = m(data.clone(), 3);
    let l = cholesky(&a).unwrap();
    // L L^T = A.
    for i in 0..3 {
        for j in 0..3 {
            let mut acc = 0.0;
            for k in 0..3 {
                acc += l.get(i, k).unwrap() * l.get(j, k).unwrap();
            }
            assert!((acc - data[i * 3 + j]).abs() < 1e-12, "at ({i}, {j})");
        }
    }
}

#[test]
fn test_the_strict_upper_triangle_is_exactly_zero() {
    // Lower-triangular is a claim about the factor, not an approximation of one.
    let a = m(vec![2.0, 1.0, 1.0, 2.0], 2);
    let l = cholesky(&a).unwrap();
    assert_eq!(l.get(0, 1).unwrap(), 0.0);
}

#[test]
fn test_the_diagonal_is_positive() {
    let a = m(vec![2.0, 1.0, 1.0, 2.0], 2);
    let l = cholesky(&a).unwrap();
    for i in 0..2 {
        assert!(l.get(i, i).unwrap() > 0.0, "diagonal entry {i}");
    }
}

#[test]
fn test_an_indefinite_matrix_is_rejected_at_the_index_that_proves_it() {
    // diag(1, -1) is invertible and indefinite: the failure is not singularity, and the second
    // diagonal entry is where it shows.
    let a = m(vec![1.0, 0.0, 0.0, -1.0], 2);
    assert!(matches!(
        cholesky(&a),
        Err(LinearError(LinearErrorEnum::NotPositiveDefinite {
            at_index: 1
        }))
    ));
}

#[test]
fn test_a_negative_leading_entry_is_rejected_at_index_zero() {
    let a = m(vec![-4.0, 0.0, 0.0, 1.0], 2);
    assert!(matches!(
        cholesky(&a),
        Err(LinearError(LinearErrorEnum::NotPositiveDefinite {
            at_index: 0
        }))
    ));
}

#[test]
fn test_a_singular_positive_semi_definite_matrix_is_rejected() {
    // [[1, 1], [1, 1]] is PSD but not positive *definite*: the second radicand is exactly zero.
    let a = m(vec![1.0, 1.0, 1.0, 1.0], 2);
    assert!(matches!(
        cholesky(&a),
        Err(LinearError(LinearErrorEnum::NotPositiveDefinite {
            at_index: 1
        }))
    ));
}

#[test]
fn test_a_rectangular_matrix_is_rejected() {
    let a = DenseMatrix::from_vec(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0], 2, 3).unwrap();
    assert!(matches!(
        cholesky(&a),
        Err(LinearError(LinearErrorEnum::NotSquare { shape: (2, 3) }))
    ));
}

#[test]
fn test_a_hermitian_complex_matrix_factors() {
    type C = Complex<f64>;
    let c = |re: f64, im: f64| Complex::new(re, im);
    // [[2, 1-i], [1+i, 3]] is Hermitian positive definite: its eigenvalues are 1 and 4.
    let a: DenseMatrix<C> = DenseMatrix::from_vec(
        vec![c(2.0, 0.0), c(1.0, -1.0), c(1.0, 1.0), c(3.0, 0.0)],
        2,
        2,
    )
    .unwrap();
    let l = cholesky(&a).expect("Hermitian positive definite");

    // The diagonal of a Cholesky factor is real and positive, complex input or not.
    for i in 0..2 {
        let d = l.get(i, i).unwrap();
        assert!(d.im.abs() < 1e-14, "diagonal {i} must be real, got {d:?}");
        assert!(d.re > 0.0);
    }
    // L L^H = A.
    for i in 0..2 {
        for j in 0..2 {
            let mut acc = c(0.0, 0.0);
            for k in 0..2 {
                acc += l.get(i, k).unwrap() * l.get(j, k).unwrap().conjugate();
            }
            let want = a.get(i, j).unwrap();
            let d = acc - want;
            assert!(
                (d.re * d.re + d.im * d.im).sqrt() < 1e-12,
                "at ({i}, {j}): {acc:?} vs {want:?}"
            );
        }
    }
}

// ---- least squares -----------------------------------------------------------------------------

#[test]
fn test_the_least_squares_fit_of_a_known_regression() {
    // Fitting y = a + b x to (1, 6), (2, 5), (3, 7), (4, 10) gives a = 3.5, b = 1.4.
    let a = DenseMatrix::from_vec(vec![1.0, 1.0, 1.0, 2.0, 1.0, 3.0, 1.0, 4.0], 4, 2).unwrap();
    let b = DenseVector::from_vec(vec![6.0_f64, 5.0, 7.0, 10.0]);
    let x = solve_least_squares(&a, &b).expect("full column rank");
    assert_eq!(x.len(), 2);
    assert!((x.as_slice()[0] - 3.5).abs() < 1e-10, "{:?}", x.as_slice());
    assert!((x.as_slice()[1] - 1.4).abs() < 1e-10, "{:?}", x.as_slice());
}

#[test]
fn test_an_exactly_determined_system_is_solved_exactly() {
    // A square full-rank system has residual zero, so least squares returns the exact solution.
    // [[2, 1], [1, 3]] x = [5, 10] has x = [1, 3].
    let a = DenseMatrix::from_vec(vec![2.0, 1.0, 1.0, 3.0], 2, 2).unwrap();
    let b = DenseVector::from_vec(vec![5.0_f64, 10.0]);
    let x = solve_least_squares(&a, &b).unwrap();
    assert!((x.as_slice()[0] - 1.0).abs() < 1e-10, "{:?}", x.as_slice());
    assert!((x.as_slice()[1] - 3.0).abs() < 1e-10, "{:?}", x.as_slice());
}

#[test]
fn test_the_residual_is_orthogonal_to_the_column_space() {
    // The defining property: A^T (A x - b) = 0. Checking it proves the answer minimises the
    // residual rather than merely being close to one that does.
    let a = DenseMatrix::from_vec(vec![1.0, 1.0, 1.0, 2.0, 1.0, 3.0, 1.0, 4.0], 4, 2).unwrap();
    let b = DenseVector::from_vec(vec![6.0_f64, 5.0, 7.0, 10.0]);
    let x = solve_least_squares(&a, &b).unwrap();

    let mut resid = [0.0f64; 4];
    for (i, slot) in resid.iter_mut().enumerate() {
        let mut acc = 0.0;
        for j in 0..2 {
            acc += a.get(i, j).unwrap() * x.as_slice()[j];
        }
        *slot = acc - b.as_slice()[i];
    }
    for j in 0..2 {
        let mut acc = 0.0;
        for (i, r) in resid.iter().enumerate() {
            acc += a.get(i, j).unwrap() * r;
        }
        assert!(acc.abs() < 1e-10, "column {j} not orthogonal: {acc}");
    }
}

#[test]
fn test_a_right_hand_side_of_the_wrong_length_is_rejected() {
    let a = DenseMatrix::from_vec(vec![1.0, 1.0, 1.0, 2.0, 1.0, 3.0, 1.0, 4.0], 4, 2).unwrap();
    let b = DenseVector::from_vec(vec![6.0_f64, 5.0]);
    assert!(matches!(
        solve_least_squares(&a, &b),
        Err(LinearError(LinearErrorEnum::LengthMismatch {
            expected: 4,
            found: 2
        }))
    ));
}

#[test]
fn test_linearly_dependent_columns_are_rejected() {
    // The second column is twice the first, so A^T A is singular and the problem has no unique
    // solution. That surfaces as the Cholesky failing, which is where it should.
    let a = DenseMatrix::from_vec(vec![1.0, 2.0, 2.0, 4.0, 3.0, 6.0], 3, 2).unwrap();
    let b = DenseVector::from_vec(vec![1.0_f64, 2.0, 3.0]);
    assert!(matches!(
        solve_least_squares(&a, &b),
        Err(LinearError(LinearErrorEnum::NotPositiveDefinite { .. }))
    ));
}

// ---- mutation-driven: every factorisation input above is 2x2 -----------------------------------

/// The Cholesky factor of a 4x4, checked entry by entry.
///
/// `cholesky` reads `a[i * n + j]` in its off-diagonal branch, where `j < i`. Replacing that `+`
/// with `-` survived the whole suite, because every square input here was 2x2: the only
/// off-diagonal entry is `(1, 0)`, and at `j = 0` the two index expressions are the same number.
///
/// A 3x3 does not settle it either. At `i = 2, j = 1` the mutated index `i*n - j` lands on
/// `a[1][2]`, which equals `a[2][1]` in a symmetric matrix. From 4x4 upwards the two diverge:
/// `i = 3, j = 1` reads `a[2][3]` where `a[3][1]` is meant, and a symmetric matrix does not make
/// those equal.
///
/// `A = L Lᴴ` for `L = [[2,0,0,0], [1,3,0,0], [4,1,2,0], [3,5,1,2]]`, so the expected factor is
/// exact in integers and the assertion needs no tolerance argument.
#[test]
fn test_the_cholesky_factor_of_a_four_by_four_is_exact() {
    #[rustfmt::skip]
    let a = DenseMatrix::from_vec(
        vec![
            4.0,  2.0,  8.0,  6.0,
            2.0, 10.0,  7.0, 18.0,
            8.0,  7.0, 21.0, 19.0,
            6.0, 18.0, 19.0, 39.0,
        ],
        4, 4,
    )
    .unwrap();

    #[rustfmt::skip]
    let expected: [f64; 16] = [
        2.0, 0.0, 0.0, 0.0,
        1.0, 3.0, 0.0, 0.0,
        4.0, 1.0, 2.0, 0.0,
        3.0, 5.0, 1.0, 2.0,
    ];

    let l = cholesky(&a).unwrap();
    for (k, (got, want)) in l.as_slice().iter().zip(expected.iter()).enumerate() {
        assert!(
            (got - want).abs() < 1e-12,
            "L[{}][{}] expected {want}, got {got}",
            k / 4,
            k % 4
        );
    }
}

/// The same matrix round-trips: `L Lᴴ` reproduces `A`.
///
/// The entry-by-entry check above pins the factor; this pins that the factor is a factor. Both
/// are needed, since an index error can produce a lower-triangular matrix that is not `A`'s.
#[test]
fn test_the_four_by_four_factor_reconstructs_the_input() {
    #[rustfmt::skip]
    let entries = vec![
        4.0,  2.0,  8.0,  6.0,
        2.0, 10.0,  7.0, 18.0,
        8.0,  7.0, 21.0, 19.0,
        6.0, 18.0, 19.0, 39.0,
    ];
    let a = DenseMatrix::from_vec(entries.clone(), 4, 4).unwrap();
    let l = cholesky(&a).unwrap();
    let ls = l.as_slice();

    for i in 0..4 {
        for j in 0..4 {
            let mut acc = 0.0_f64;
            for k in 0..4 {
                acc += ls[i * 4 + k] * ls[j * 4 + k];
            }
            assert!(
                (acc - entries[i * 4 + j]).abs() < 1e-12,
                "(L Lᴴ)[{i}][{j}] expected {}, got {acc}",
                entries[i * 4 + j]
            );
        }
    }
}

/// A least-squares fit with three unknowns, solved exactly.
///
/// Every least-squares case above has an `n x 2` design matrix, so the normal equations are 2x2
/// and both substitution loops run with `n = 2`. At that size three separate index mutations are
/// invisible: `lf[i*n + j]` and `lf[i*n - j]` agree at `j = 0`, which is the only forward index;
/// `lf[j*n + i]` and `lf[j*n - i]` agree at `i = 0`, the only backward one; and widening the
/// backward loop bound adds terms that multiply an `x[j]` still holding zero.
///
/// Fitting `2 + 3x - x²` at `x = 0..4` gives an overdetermined but consistent system, so the
/// least-squares solution is the exact polynomial and the expected value comes from the
/// polynomial rather than from running the solver.
#[test]
fn test_a_three_parameter_least_squares_fit_recovers_the_exact_polynomial() {
    // Rows are [1, x, x²] for x = 0, 1, 2, 3, 4.
    #[rustfmt::skip]
    let a = DenseMatrix::from_vec(
        vec![
            1.0, 0.0,  0.0,
            1.0, 1.0,  1.0,
            1.0, 2.0,  4.0,
            1.0, 3.0,  9.0,
            1.0, 4.0, 16.0,
        ],
        5, 3,
    )
    .unwrap();
    // 2 + 3x - x² evaluated at the same points.
    let b = DenseVector::from_vec(vec![2.0_f64, 4.0, 4.0, 2.0, -2.0]);

    let x = solve_least_squares(&a, &b).unwrap();
    let expected = [2.0_f64, 3.0, -1.0];

    assert_eq!(x.len(), 3);
    for (k, want) in expected.iter().enumerate() {
        assert!(
            (x.as_slice()[k] - want).abs() < 1e-9,
            "coefficient {k} expected {want}, got {}",
            x.as_slice()[k]
        );
    }
}

/// The same fit with a residual, so the solution is a genuine projection rather than an exact hit.
///
/// A consistent system can be solved by any method that inverts the normal equations correctly;
/// perturbing one observation makes the normal equations do real work, and the answer is then
/// pinned by the residual being orthogonal to the column space, which is what least squares means.
#[test]
fn test_a_three_parameter_fit_leaves_a_residual_orthogonal_to_the_columns() {
    #[rustfmt::skip]
    let entries = vec![
        1.0, 0.0,  0.0,
        1.0, 1.0,  1.0,
        1.0, 2.0,  4.0,
        1.0, 3.0,  9.0,
        1.0, 4.0, 16.0,
    ];
    let a = DenseMatrix::from_vec(entries.clone(), 5, 3).unwrap();
    let obs = [2.0_f64, 4.0, 4.5, 2.0, -2.0];
    let b = DenseVector::from_vec(obs.to_vec());

    let x = solve_least_squares(&a, &b).unwrap();

    // r = b − A x, then Aᵀ r = 0 to working precision.
    let mut r = [0.0_f64; 5];
    for (i, slot) in r.iter_mut().enumerate() {
        let mut ax = 0.0;
        for k in 0..3 {
            ax += entries[i * 3 + k] * x.as_slice()[k];
        }
        *slot = obs[i] - ax;
    }
    for k in 0..3 {
        let mut dot = 0.0_f64;
        for (i, ri) in r.iter().enumerate() {
            dot += entries[i * 3 + k] * ri;
        }
        assert!(
            dot.abs() < 1e-9,
            "column {k} of A must be orthogonal to the residual, got {dot}"
        );
    }
}

// ---- mutation-driven: every least-squares fixture had two unknowns -----------------------------

/// Least squares with three unknowns, which no earlier fixture had.
///
/// Every matrix passed to `solve_least_squares` was `n x 2`. Both substitutions index the factor as
/// `i * n + j`, and at `n = 2` the only inner iteration has one of the two indices at zero, where
/// `i * n + j` and `i * n - j` are the same number. Three mutants of those indices survived on
/// that coincidence alone.
///
/// Fitting `2 − 3t + t²` at `t = 1..5` gives a 5x3 Vandermonde system whose right-hand side lies
/// exactly in the column space, so the least-squares answer is the polynomial's own coefficients
/// and the residual is zero. `AᴴA` is `[[5, 15, 55], [15, 55, 225], [55, 225, 979]]`, determinant
/// 700, comfortably positive definite.
#[test]
fn test_the_least_squares_fit_of_a_quadratic_with_three_unknowns() {
    #[rustfmt::skip]
    let a = DenseMatrix::from_vec(
        vec![
            1.0, 1.0,  1.0,
            1.0, 2.0,  4.0,
            1.0, 3.0,  9.0,
            1.0, 4.0, 16.0,
            1.0, 5.0, 25.0,
        ],
        5, 3,
    ).unwrap();
    let b = DenseVector::from_vec(vec![0.0_f64, 0.0, 2.0, 6.0, 12.0]);
    let x = solve_least_squares(&a, &b).expect("full column rank");
    for (i, want) in [2.0, -3.0, 1.0].iter().enumerate() {
        assert!(
            (x.get(i).unwrap() - want).abs() < 1e-9,
            "coefficient {i} was {}, expected {want}",
            x.get(i).unwrap()
        );
    }
}

/// `s·A x = t·b` has the solution `(t/s)·x`, for every pair of scales at which the entries and the
/// solution are values of the type. `A = [[1, 1], [1, 2], [1, 3]]` and `b = (3, 5, 7)` give
/// `x = (1, 2)`.
#[test]
fn test_least_squares_scales_with_both_sides_over_the_exponent_range() {
    // Two factors, because the power itself leaves the type below 2^-1022.
    let pow = |e: i32| 2f64.powi(e / 2) * 2f64.powi(e - e / 2);
    for (s, t) in [
        (0, 0),
        (-1074, -1074),
        (-1074, -60),
        (-1000, 20),
        (-600, 400),
        (0, -1000),
        (0, 1020),
        (1000, 1020),
        (1020, 0),
        (1020, -30),
    ] {
        let a = [1.0, 1.0, 1.0, 2.0, 1.0, 3.0].map(|v| v * pow(s)).to_vec();
        let b = [3.0, 5.0, 7.0].map(|v| v * pow(t)).to_vec();
        let a = DenseMatrix::from_vec(a, 3, 2).expect("six entries");
        let x = solve_least_squares(&a, &DenseVector::from_vec(b)).expect("full column rank");
        for (got, want) in x.as_slice().iter().zip([1.0, 2.0]) {
            let want = want * pow(t - s);
            assert!(
                (got / want - 1.0).abs() < 1e-12,
                "2^{s}, 2^{t}: {got:e} against {want:e}"
            );
        }
    }
}

/// The smallest positive value on both sides: `u·x = u` has the solution one.
#[test]
fn test_least_squares_of_the_smallest_subnormals() {
    let u = f64::from_bits(1);
    let a = DenseMatrix::from_vec(vec![u], 1, 1).expect("one entry");
    let x = solve_least_squares(&a, &DenseVector::from_vec(vec![u])).expect("a non-zero column");
    assert_eq!(x.as_slice(), &[1.0]);

    // A zero right-hand side has the zero solution at any scale of the matrix.
    let x = solve_least_squares(&a, &DenseVector::from_vec(vec![0.0])).expect("a non-zero column");
    assert_eq!(x.as_slice(), &[0.0]);
}

/// The ratio of the two scales leaves the type at either end while the solution stays inside it.
#[test]
fn test_least_squares_where_the_ratio_of_the_scales_leaves_the_type() {
    let solve = |a: Vec<f64>, b: Vec<f64>| {
        let n = b.len();
        let a = DenseMatrix::from_vec(a, n, n).expect("a square matrix");
        solve_least_squares(&a, &DenseVector::from_vec(b)).expect("full rank")
    };
    let pow = |e: i32| 2f64.powi(e);

    // 2^24 / (1.5 · 2^-1000) = 4/3 · 2^1023.
    let x = solve(vec![1.5 * pow(-1000)], vec![pow(24)]);
    let want = 4.0 / 3.0 * pow(1023);
    assert!((x.as_slice()[0] / want - 1.0).abs() < 1e-14, "{x:?}");

    // 2^-600 / 2^600 underflows, 2^-600 / 2^100 does not.
    let x = solve(
        vec![pow(600), 0.0, 0.0, pow(100)],
        vec![pow(-600), pow(-600)],
    );
    assert_eq!(x.as_slice(), &[0.0, pow(-700)]);
}

/// The largest entry of `b` does not enter a solution that an entry far below it determines. The
/// products `a·b` that do enter are in range.
#[test]
fn test_least_squares_with_entries_further_apart_than_the_exponent_range() {
    let solve = |a: Vec<f64>, b: Vec<f64>| {
        let (m, n) = (b.len(), a.len() / b.len());
        let a = DenseMatrix::from_vec(a, m, n).expect("the shape");
        let x = solve_least_squares(&a, &DenseVector::from_vec(b)).expect("full column rank");
        x.as_slice().to_vec()
    };
    let close = |got: &[f64], want: &[f64]| {
        for (g, w) in got.iter().zip(want) {
            assert!((g / w - 1.0).abs() < 1e-14, "{got:?} against {want:?}");
        }
    };
    // `x = (0·1e300 + 1·1e-300) / 1`.
    close(&solve(vec![0.0, 1.0], vec![1e300, 1e-300]), &[1e-300]);
    // `x = 1e-200 · 1e150 / (1 + 1e-400)`.
    close(
        &solve(vec![0.0, 1e-200, 1.0], vec![1e300, 1e150, 0.0]),
        &[1e-50],
    );
    // Two unknowns, one from each end of the range: `x₁ = 1e300 / 2`, `x₂ = (1e-300 + 3e-300) / 2`.
    close(
        &solve(
            vec![2.0, 0.0, 0.0, 1.0, 0.0, 1.0],
            vec![1e300, 1e-300, 3e-300],
        ),
        &[5e299, 2e-300],
    );
    // The square of the second column is subnormal and its reciprocal is infinite. The columns are
    // orthogonal, so `x₁ = 3e-300 / 1` and `x₂ = 1e-200 / 1e-157`.
    let x = solve(
        vec![1.0, 0.0, 0.0, 1e-157, 0.0, 0.0],
        vec![3e-300, 1e-200, 1e300],
    );
    close(&x[..1], &[3e-300]);
    // The subnormal square `1e-314` is a multiple of 5e-324, which leaves ten digits.
    assert!((x[1] / 1e-43 - 1.0).abs() < 1e-9, "{x:?}");
    // `AᵀA = [[2, 1], [1, 2]]` and `Aᵀb = (3, 3)·1e-300`, scaled by `s = 1e-10`: `x = (1, 1)·1e-290`.
    let a = [1.0, 0.0, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0].map(|v| v * 1e-10);
    close(
        &solve(a.to_vec(), vec![1e-300, 1e-300, 2e-300, 1e300]),
        &[1e-290, 1e-290],
    );
}
