/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The tensor-train solvers against known solutions: manufactured linear systems, least-squares
//! optimality, published spin-chain energies, and closed-form time evolution.

use deep_causality_algebra::{ConjugateScalar, Real};
use deep_causality_num::{Float106, One, Zero};
use deep_causality_num_complex::Complex;
use deep_causality_tensor::{
    CausalTensor, CausalTensorError, CausalTensorTrain, CausalTensorTrainOperator, SolveConfig,
    TensorTrain, TensorTrainOperator, Truncation, solve,
};

type C = Complex<f64>;

fn i_unit() -> C {
    Complex::new(0.0, 1.0)
}

fn c(re: f64, im: f64) -> C {
    Complex::new(re, im)
}

fn no_truncation() -> Truncation<f64> {
    Truncation::by_bond(usize::MAX).expect("positive bond")
}

fn config(sweeps: usize, tol: f64, ridge: f64) -> SolveConfig<f64> {
    SolveConfig::new(sweeps, tol, ridge).expect("valid config")
}

fn indices(dims: &[usize]) -> Vec<Vec<usize>> {
    dims.iter().fold(vec![vec![]], |acc, &n| {
        acc.iter()
            .flat_map(|p| {
                (0..n).map(move |i| {
                    let mut q = p.clone();
                    q.push(i);
                    q
                })
            })
            .collect()
    })
}

/// The operator with matrix entries `f(row, col)`, rows and columns in row-major site order.
fn operator<F: Fn(usize, usize) -> C>(
    out: &[usize],
    inp: &[usize],
    f: F,
) -> CausalTensorTrainOperator<C> {
    let layout: Vec<usize> = out.iter().zip(inp).flat_map(|(&o, &i)| [o, i]).collect();
    let flat = |t: &[usize], dims: &[usize], leg: usize| {
        dims.iter()
            .enumerate()
            .fold(0, |a, (k, &n)| a * n + t[2 * k + leg])
    };
    let dense = CausalTensor::from_shape_fn(&layout, |t| f(flat(t, out, 0), flat(t, inp, 1)));
    CausalTensorTrainOperator::from_dense(&dense, out, inp, &no_truncation()).expect("layout")
}

fn state<F: Fn(usize) -> C>(dims: &[usize], f: F) -> CausalTensorTrain<C> {
    let data = (0..dims.iter().product()).map(f).collect();
    CausalTensorTrain::from_dense(
        &CausalTensor::new(data, dims.to_vec()).expect("shape"),
        &no_truncation(),
    )
    .expect("tt-svd")
}

fn vector(t: &CausalTensorTrain<C>) -> Vec<C> {
    t.to_dense().expect("small tensor").as_slice().to_vec()
}

fn norm(v: &[C]) -> f64 {
    v.iter().map(|z| z.modulus_squared()).sum::<f64>().sqrt()
}

fn distance(a: &[C], b: &[C]) -> f64 {
    assert_eq!(a.len(), b.len());
    norm(&a.iter().zip(b).map(|(x, y)| *x - *y).collect::<Vec<_>>())
}

fn matvec<F: Fn(usize, usize) -> C>(f: F, rows: usize, x: &[C]) -> Vec<C> {
    (0..rows)
        .map(|r| {
            x.iter()
                .enumerate()
                .fold(C::zero(), |a, (k, v)| a + f(r, k) * *v)
        })
        .collect()
}

fn ripple(i: usize, seed: f64) -> C {
    let t = i as f64;
    c((1.3 * t + seed).sin(), (0.7 * t * t - seed).cos())
}

// ---- linear ---------------------------------------------------------------------------------

/// Diagonally dominant, neither symmetric nor Hermitian: |diagonal| = 13, each off-diagonal row
/// sum is below 0.5·√2·11.
fn dominant(r: usize, k: usize) -> C {
    if r == k {
        c(12.0, 5.0)
    } else {
        c(0.5, 0.0) * ripple(17 * r + k, 0.3)
    }
}

#[test]
fn test_linear_recovers_the_solution_of_a_non_hermitian_system() {
    let dims = [2usize, 3, 2];
    let a = operator(&dims, &dims, dominant);
    let want = state(&dims, |i| ripple(i, 0.9));
    let b = state(&dims, |r| matvec(dominant, 12, &vector(&want))[r]);
    let x = solve::linear(&a, &b, 6, &config(50, 1e-12, 0.0)).expect("converges");
    assert_eq!(x.phys_dims(), &dims);
    let w = vector(&want);
    // The error is the residual times ‖A⁻¹‖‖A‖, which dominance keeps below 5.
    assert!(distance(&vector(&x), &w) <= 1e-11 * norm(&w));
}

/// The solution is linear in the right-hand side at every scale of it. The 3×3 solution has rank 3,
/// so the first sweep at the seed rank 2 is not yet accurate and the relative residual must say so.
#[test]
fn test_linear_is_homogeneous_in_the_right_hand_side() {
    let dims = [3usize, 3];
    let a = operator(&dims, &dims, dominant);
    let want = state(&dims, |i| ripple(i, 0.9));
    let b = a.apply(&want, &no_truncation()).expect("square");
    let w = vector(&want);
    for scale in [1e-150, 1e-40, 1e-16, 1e40, 1e150] {
        let x = solve::linear(&a, &b.scale(c(scale, 0.0)), 3, &config(50, 1e-12, 0.0))
            .expect("converges");
        let back = vector(&x.scale(c(1.0 / scale, 0.0)));
        assert!(distance(&back, &w) <= 1e-11 * norm(&w), "scale {scale:e}");
    }
}

#[test]
fn test_linear_with_a_zero_right_hand_side_is_zero() {
    let a = operator(&[2, 3], &[2, 3], dominant);
    let x = solve::linear(
        &a,
        &CausalTensorTrain::zeros(&[2, 3]),
        6,
        &config(5, 1e-12, 0.0),
    )
    .expect("trivial");
    assert_eq!(x.phys_dims(), &[2, 3]);
    assert!(vector(&x).iter().all(|v| *v == C::zero()));
}

/// For a tall complex operator the result is the least-squares solution: the residual is
/// orthogonal to the range, `Aᴴ(A·x − b) = 0`, although `b` is not in the range.
#[test]
fn test_linear_rectangular_solves_the_least_squares_problem() {
    let (out, inp) = ([3usize, 4], [2usize, 3]);
    let f = |r: usize, k: usize| {
        ripple(7 * r + 3 * k + r * k, 0.3) + if r == 2 * k { c(3.0, -2.0) } else { C::zero() }
    };
    let a = operator(&out, &inp, f);
    let b = state(&out, |r| ripple(r, 1.7));
    let x = solve::linear(&a, &b, 4, &config(100, 1e-12, 0.0)).expect("converges");
    assert_eq!(x.phys_dims(), &inp);
    let ax = matvec(f, 12, &vector(&x));
    let bv = vector(&b);
    let r: Vec<C> = ax.iter().zip(&bv).map(|(p, q)| *p - *q).collect();
    assert!(norm(&r) > 0.1 * norm(&bv), "the fixture is inconsistent");
    let gradient = matvec(|k, r| f(r, k).conjugate(), 6, &r);
    let scale = norm(&matvec(|k, r| f(r, k).conjugate(), 6, &bv));
    assert!(norm(&gradient) <= 1e-10 * scale);
}

/// A 3×3 full-rank solution needs bond 3.
#[test]
fn test_linear_rank_limit_and_convergence_report() {
    let dims = [3usize, 3];
    let a = operator(&dims, &dims, dominant);
    let b = a
        .apply(&state(&dims, |i| ripple(i, 0.9)), &no_truncation())
        .expect("square");
    let cfg = config(30, 1e-10, 0.0);
    assert_eq!(
        solve::linear(&a, &b, 3, &cfg)
            .expect("converges")
            .bond_dims(),
        vec![3]
    );
    assert_eq!(
        solve::linear(&a, &b, 2, &cfg),
        Err(CausalTensorError::SweepDidNotConverge)
    );
    // One sweep at the seed rank 2 leaves the third direction unresolved.
    assert_eq!(
        solve::linear(&a, &b, 3, &config(1, 1e-10, 0.0)),
        Err(CausalTensorError::SweepDidNotConverge)
    );
}

#[test]
fn test_linear_single_site_and_shape_check() {
    let a = operator(&[5], &[5], dominant);
    let want: Vec<C> = (0..5).map(|i| ripple(i, 0.9)).collect();
    let b = state(&[5], |r| matvec(dominant, 5, &want)[r]);
    let x = solve::linear(&a, &b, 1, &config(1, 1e-13, 0.0)).expect("direct solve");
    assert!(distance(&vector(&x), &want) <= 1e-12 * norm(&want));

    let tall = operator(&[3, 4], &[2, 3], dominant);
    assert_eq!(
        solve::linear(
            &tall,
            &state(&[2, 3], |i| ripple(i, 0.1)),
            2,
            &config(1, 1.0, 0.0)
        ),
        Err(CausalTensorError::ShapeMismatch)
    );
}

/// Local systems whose leading pivots vanish or are negligible need row exchanges.
#[test]
fn test_linear_exchanges_rows_of_the_local_system() {
    // A weighted cyclic shift: every leading pivot of the first three columns is zero.
    let shift = |r: usize, k: usize| {
        if k == (r + 2) % 4 || k == (r + 1) % 4 {
            c((r + 2 * k + 1) as f64, 1.0)
        } else {
            C::zero()
        }
    };
    // Elimination on the entry 1e-20 loses the second equation entirely.
    let graded = |r: usize, k: usize| {
        if (r, k) == (0, 0) {
            c(1e-20, 0.0)
        } else {
            C::one() + c((r * k) as f64, 0.0)
        }
    };
    // A large entry above the diagonal is not a pivot candidate.
    let upper = |r: usize, k: usize| match (r, k) {
        (1, 2) => c(5.0, 0.0),
        _ if r == k => C::one(),
        _ => C::zero(),
    };
    check_single_site(3, upper);
    check_single_site(4, shift);
    check_single_site(3, graded);
}

fn check_single_site<F: Fn(usize, usize) -> C + Copy>(n: usize, f: F) {
    let a = operator(&[n], &[n], f);
    let want: Vec<C> = (0..n).map(|i| ripple(i, 0.9)).collect();
    let b = state(&[n], |r| matvec(f, n, &want)[r]);
    let x = solve::linear(&a, &b, 1, &config(1, 1e-12, 0.0)).expect("direct solve");
    assert!(distance(&vector(&x), &want) <= 1e-11 * norm(&want));
}

/// The ridge adds `ε·I` to the local system; on one site that is the whole operator.
#[test]
fn test_linear_ridge_shifts_the_local_system() {
    let a = operator(
        &[2],
        &[2],
        |r, k| if r == k { c(2.0, 0.0) } else { C::zero() },
    );
    let b = state(&[2], |r| c(6.0 * (r + 1) as f64, 0.0));
    // (2 + 1)·x = b, with relative residual |2·b/3 − b| / |b| = 1/3.
    let x = solve::linear(&a, &b, 1, &config(1, 0.34, 1.0)).expect("within tolerance");
    assert!(distance(&vector(&x), &[c(2.0, 0.0), c(4.0, 0.0)]) <= 1e-14);
    assert_eq!(
        solve::linear(&a, &b, 1, &config(1, 0.33, 1.0)),
        Err(CausalTensorError::SweepDidNotConverge)
    );
}

/// The same law on two sites: with `x = P·z`, `P` the fixed first core, the second core solves
/// `Pᴴ(A·P·z − b) + ε·z = 0`.
#[test]
fn test_linear_last_core_satisfies_the_regularized_projection() {
    let dims = [2usize, 3];
    let ridge = 0.7;
    let a = operator(&dims, &dims, dominant);
    let b = state(&dims, |i| ripple(i, 0.9));
    let x = solve::linear(&a, &b, 2, &config(1, 10.0, ridge)).expect("loose tolerance");
    let ax = matvec(dominant, 6, &vector(&x));
    let bv = vector(&b);
    let g = x.cores();
    for r in 0..2 {
        for n in 0..3 {
            let z = *g[1].get(&[r, n, 0]).expect("in range");
            let projected = (0..2).fold(z * c(ridge, 0.0), |acc, i| {
                let p = *g[0].get(&[0, i, r]).expect("in range");
                acc + p.conjugate() * (ax[3 * i + n] - bv[3 * i + n])
            });
            assert!(projected.modulus() <= 1e-12, "entry ({r}, {n})");
        }
    }
}

/// A rank-2 solution on four sites of distinct extents, solved at rank 2: no local problem spans
/// the whole space, so every site must see the correct projection of `A` and `b`.
#[test]
fn test_linear_on_a_rank_limited_chain() {
    let dims = [3usize, 4, 5, 3];
    let coupling = CausalTensorTrainOperator::from_cores(
        [[1usize, 3, 2], [2, 4, 3], [3, 5, 2], [2, 3, 1]]
            .iter()
            .enumerate()
            .map(|(k, &[l, n, r])| {
                let data = (0..l * n * n * r).map(|i| ripple(i, k as f64)).collect();
                CausalTensor::new(data, vec![l, n, n, r]).expect("core")
            })
            .collect(),
    )
    .expect("bonds agree");
    let size = norm(coupling.to_dense().expect("small operator").as_slice());
    // ‖coupling‖ ≤ 2 against 5·I: the condition number is at most 7/3.
    let a = CausalTensorTrainOperator::identity(&dims)
        .scale(c(4.0, 3.0))
        .add(&coupling.scale(c(2.0 / size, 0.0)))
        .expect("same dims");
    let want = CausalTensorTrain::from_cores(
        [[1usize, 3, 2], [2, 4, 2], [2, 5, 2], [2, 3, 1]]
            .iter()
            .enumerate()
            .map(|(k, &[l, n, r])| {
                let data = (0..l * n * r).map(|i| ripple(i, 5.0 + k as f64)).collect();
                CausalTensor::new(data, vec![l, n, r]).expect("core")
            })
            .collect(),
    )
    .expect("bonds agree");
    let b = a.apply(&want, &no_truncation()).expect("square");
    let x = solve::linear(&a, &b, 2, &config(40, 1e-10, 0.0)).expect("converges");
    assert_eq!(x.bond_dims(), vec![2, 2, 2]);
    let w = vector(&want);
    assert!(distance(&vector(&x), &w) <= 1e-9 * norm(&w));
}

// ---- fit ------------------------------------------------------------------------------------

fn full_samples<F: Fn(&[usize]) -> C>(dims: &[usize], f: F) -> Vec<(Vec<usize>, C)> {
    indices(dims)
        .into_iter()
        .map(|i| {
            let v = f(&i);
            (i, v)
        })
        .collect()
}

/// The factors `(1, i)` and `(1, i, 0)` have a zero sum of squares but a positive sum of squared
/// moduli, so the normal equations are solvable only in their Hermitian form.
#[test]
fn test_fit_uses_hermitian_normal_equations() {
    let (u, v) = ([C::one(), i_unit()], [C::one(), i_unit(), C::zero()]);
    let samples = full_samples(&[2, 3], |i| u[i[0]] * v[i[1]]);
    let t = solve::fit(&[2, 3], 1, &samples, &config(3, 1e-12, 0.0)).expect("rank one");
    assert_eq!(t.bond_dims(), vec![1]);
    for (i, want) in &samples {
        assert!((t.eval(i).expect("in range") - *want).modulus() <= 1e-12);
    }
}

#[test]
fn test_fit_recovers_a_complex_train_with_distinct_extents() {
    let dims = [3usize, 2, 4];
    let target = CausalTensorTrain::from_cores(vec![
        CausalTensor::new((0..6).map(|i| ripple(i, 0.2)).collect(), vec![1, 3, 2]).expect("core"),
        CausalTensor::new((0..8).map(|i| ripple(i, 1.2)).collect(), vec![2, 2, 2]).expect("core"),
        CausalTensor::new((0..8).map(|i| ripple(i, 2.2)).collect(), vec![2, 4, 1]).expect("core"),
    ])
    .expect("bonds agree");
    let samples = full_samples(&dims, |i| target.eval(i).expect("in range"));
    let t = solve::fit(&dims, 2, &samples, &config(200, 1e-9, 1e-14)).expect("converges");
    assert_eq!(t.bond_dims(), vec![2, 2]);
    let w = vector(&target);
    // `tol` bounds the root-mean-square error over the 24 sampled entries.
    assert!(distance(&vector(&t), &w) <= 1.01e-9 * 24f64.sqrt());
}

/// Completion of a rank-2 tensor on five sites from three quarters of its entries. Every site sees
/// a different, incomplete set of samples, so its features must be the exact partial products.
#[test]
fn test_fit_completes_a_rank_two_tensor() {
    let dims = [3usize, 5, 4, 5, 3];
    let f = |i: &[usize]| {
        let term = |w: f64| {
            i.iter().enumerate().fold(C::one(), |acc, (k, &v)| {
                let a = w * (v as f64) * (1.0 + 0.3 * k as f64);
                acc * c(1.0 + 0.5 * a.cos(), 0.5 * a.sin())
            })
        };
        term(0.6) + term(1.7)
    };
    let all = full_samples(&dims, f);
    let known: Vec<_> = all
        .iter()
        .filter(|(i, _)| !(i.iter().sum::<usize>() + i[1] * i[3]).is_multiple_of(4))
        .cloned()
        .collect();
    let t = solve::fit(&dims, 2, &known, &config(200, 1e-10, 0.0)).expect("converges");
    for (i, v) in &all {
        assert!(
            (t.eval(i).expect("in range") - *v).modulus() <= 1e-6,
            "{i:?}"
        );
    }
}

/// A generic [2, 2, 2, 2] tensor has ranks 2, 4, 2: the product of the extents on the smaller side.
#[test]
fn test_fit_bonds_reach_the_full_unfolding_rank() {
    let dims = [2usize; 4];
    let samples = full_samples(&dims, |i| ripple(i.iter().fold(0, |a, &v| 2 * a + v), 0.9));
    let t = solve::fit(&dims, 9, &samples, &config(20, 1e-9, 0.0)).expect("full rank");
    assert_eq!(t.bond_dims(), vec![2, 4, 2]);
}

/// Repeated samples of one entry are fitted by their mean, and the ridge shrinks it.
#[test]
fn test_fit_single_site_is_the_regularized_sample_mean() {
    let samples = vec![
        (vec![0], c(1.0, 2.0)),
        (vec![0], c(3.0, -4.0)),
        (vec![2], c(6.0, 0.0)),
    ];
    // Residuals are ±(1, −3), ±(1, −3), 0: mean square 20/3.
    let rms = (20.0f64 / 3.0).sqrt();
    let t = solve::fit(&[3], 1, &samples, &config(1, rms * (1.0 + 1e-12), 0.0)).expect("mean");
    assert_eq!(vector(&t), vec![c(2.0, -1.0), C::zero(), c(6.0, 0.0)]);
    assert_eq!(
        solve::fit(&[3], 1, &samples, &config(1, rms * (1.0 - 1e-12), 0.0)),
        Err(CausalTensorError::SweepDidNotConverge)
    );
    // n·mean / (n + ridge)
    let r = solve::fit(&[3], 1, &samples, &config(1, 10.0, 2.0)).expect("loose tolerance");
    assert!(distance(&vector(&r), &[c(1.0, -0.5), C::zero(), c(2.0, 0.0)]) <= 1e-15);
}

/// `Σ_r s_r·a_r(i)·b_r(j)·c_r(k)·d_r(l)` over orthonormal Fourier columns, `s = (8, 4, 2, 1)`. Its
/// best approximation of rank 2 keeps the two leading terms and misses it by `sqrt(2² + 1²)`
/// (Eckart–Young). Alternating least squares reaches that optimum only if every site minimizes the
/// misfit itself.
#[test]
fn test_fit_reaches_the_best_low_rank_approximation() {
    let dims = [4usize, 6, 5, 4];
    let column = |n: usize, r: usize, i: usize| {
        let a = core::f64::consts::TAU * (r * i) as f64 / n as f64;
        c(a.cos(), a.sin()) * c(1.0 / (n as f64).sqrt(), 0.0)
    };
    let f = |i: &[usize]| {
        [8.0, 4.0, 2.0, 1.0]
            .iter()
            .enumerate()
            .fold(C::zero(), |acc, (r, s)| {
                acc + (0..4).fold(c(*s, 0.0), |p, k| p * column(dims[k], r, i[k]))
            })
    };
    let samples = full_samples(&dims, f);
    let optimum = (5.0 / samples.len() as f64).sqrt();
    let t = solve::fit(
        &dims,
        2,
        &samples,
        &config(100, optimum * (1.0 + 1e-9), 0.0),
    )
    .expect("reaches the optimum");
    assert_eq!(t.bond_dims(), vec![2, 2, 2]);
    assert_eq!(
        solve::fit(&dims, 2, &samples, &config(5, optimum * (1.0 - 1e-9), 0.0)),
        Err(CausalTensorError::SweepDidNotConverge)
    );
}

/// After a sweep the last updated core solves its ridge-regularized normal equations: with the
/// other cores fixed, `Σ conj(φ)·(prediction − value) + ε·core = 0`. The data have no exact fit.
#[test]
fn test_fit_last_core_satisfies_the_regularized_normal_equations() {
    let ridge = 0.7;
    // The backward half of the sweep ends on site 1 for three sites; for two sites it is empty.
    for dims in [vec![3usize, 5], vec![3, 5, 4]] {
        let samples = full_samples(&dims, |i| ripple(i.iter().fold(0, |a, &v| 7 * a + v), 0.9));
        let t = solve::fit(&dims, 2, &samples, &config(1, 1e3, ridge)).expect("loose tolerance");
        let g = t.cores();
        let right = |idx: &[usize], b: usize| match g.get(2) {
            Some(core) => *core.get(&[b, idx[2], 0]).expect("in range"),
            None => C::one(),
        };
        let (rl, rr) = (g[1].shape()[0], g[1].shape()[2]);
        for n in 0..dims[1] {
            for a in 0..rl {
                for b in 0..rr {
                    let core = *g[1].get(&[a, n, b]).expect("in range");
                    let gradient = samples.iter().filter(|(i, _)| i[1] == n).fold(
                        core * c(ridge, 0.0),
                        |acc, (i, value)| {
                            let phi = *g[0].get(&[0, i[0], a]).expect("in range") * right(i, b);
                            let misfit = t.eval(i).expect("in range") - *value;
                            acc + phi.conjugate() * misfit
                        },
                    );
                    assert!(gradient.modulus() <= 1e-12, "slice {n}, entry ({a}, {b})");
                }
            }
        }
    }
}

#[test]
fn test_fit_error_variants() {
    let cfg = config(5, 1e-9, 1e-14);
    let one = vec![(vec![0, 0], C::one())];
    let fit = |shape: &[usize], s: &[(Vec<usize>, C)]| solve::fit(shape, 1, s, &cfg);
    assert_eq!(fit(&[], &one), Err(CausalTensorError::EmptyTensor));
    assert_eq!(fit(&[2, 0], &one), Err(CausalTensorError::EmptyTensor));
    assert_eq!(fit(&[2, 2], &[]), Err(CausalTensorError::EmptyTensor));
    assert_eq!(fit(&[2], &one), Err(CausalTensorError::DimensionMismatch));
    assert_eq!(
        fit(&[2, 2], &[(vec![0, 2], C::one())]),
        Err(CausalTensorError::IndexOutOfBounds)
    );
    // The 2×2 identity has rank 2.
    let id = full_samples(&[2, 2], |i| if i[0] == i[1] { C::one() } else { C::zero() });
    assert_eq!(
        fit(&[2, 2], &id),
        Err(CausalTensorError::SweepDidNotConverge)
    );
}

// ---- eigen ----------------------------------------------------------------------------------

/// The open spin-½ Heisenberg chain `Σ_k S_k·S_{k+1}` with a twist `θ` per bond:
/// `Σ ½(e^{iθ} S⁺S⁻ + e^{−iθ} S⁻S⁺) + S^z S^z`. A site-dependent rotation about z removes the twist,
/// so the spectrum is that of the untwisted chain while the matrix is complex Hermitian.
fn heisenberg(sites: usize, theta: f64) -> CausalTensorTrainOperator<C> {
    let site = |entries: [f64; 4], s: C| {
        CausalTensor::new(
            entries.iter().map(|&e| c(e, 0.0) * s).collect(),
            vec![1, 2, 2, 1],
        )
        .expect("core")
    };
    let (up, down) = ([0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0]);
    let (z, id) = ([0.5, 0.0, 0.0, -0.5], [1.0, 0.0, 0.0, 1.0]);
    let twist = c(theta.cos(), theta.sin());
    let mut terms = Vec::new();
    for k in 0..sites - 1 {
        for (left, right, s) in [
            (up, down, twist * c(0.5, 0.0)),
            (down, up, twist.conjugate() * c(0.5, 0.0)),
            (z, z, C::one()),
        ] {
            let cores = (0..sites)
                .map(|j| {
                    if j == k {
                        site(left, s)
                    } else if j == k + 1 {
                        site(right, C::one())
                    } else {
                        site(id, C::one())
                    }
                })
                .collect();
            terms.push(CausalTensorTrainOperator::from_cores(cores).expect("unit bonds"));
        }
    }
    let first = terms.remove(0);
    terms
        .iter()
        .fold(first, |a, b| a.add(b).expect("same dims"))
        .round(&Truncation::by_tol(1e-13).expect("valid"))
        .expect("round")
}

/// Ground energies of the open chain: −3/4 for two sites, −(3 + 2√3)/4 for four (both
/// non-degenerate singlets; e.g. Bonner and Fisher, Phys. Rev. 135, A640, 1964).
#[test]
fn test_eigen_matches_the_heisenberg_ground_energies() {
    for (sites, energy) in [(2usize, -0.75), (4, -(3.0 + 2.0 * 3f64.sqrt()) / 4.0)] {
        for theta in [0.0, 0.6] {
            let h = heisenberg(sites, theta);
            let (lambda, v) = solve::eigen(&h, 4, &config(60, 1e-9, 0.0)).expect("converges");
            // The Rayleigh quotient is accurate to the square of the residual.
            assert!((lambda - c(energy, 0.0)).modulus() <= 1e-13 * 10.0);
            assert!((v.norm().expect("norm").re() - 1.0).abs() <= 1e-12);
            let hv = h.apply(&v, &no_truncation()).expect("square");
            assert!(distance(&vector(&hv), &vector(&v.scale(lambda))) <= 1.1e-9);
        }
    }
}

/// The lowest eigenvalue of a sum of single-site Hermitian terms is the sum of the site minima,
/// here on sites of extent 2, 3 and 2 with a complex eigenvector.
#[test]
fn test_eigen_on_distinct_extents() {
    // [[1, 2i], [−2i, 1]] has eigenvalues −1 and 3; diag(4, −5, 1) has minimum −5.
    let small = |r: usize, k: usize| match (r, k) {
        (0, 1) => c(0.0, 2.0),
        (1, 0) => c(0.0, -2.0),
        _ => C::one(),
    };
    let wide = [4.0, -5.0, 1.0];
    let dims = [2usize, 3, 2];
    let a = operator(&dims, &dims, |r, k| {
        let (r0, r1, r2) = (r / 6, r / 2 % 3, r % 2);
        let (k0, k1, k2) = (k / 6, k / 2 % 3, k % 2);
        let mut v = C::zero();
        if r1 == k1 && r2 == k2 {
            v += small(r0, k0);
        }
        if r0 == k0 && r2 == k2 && r1 == k1 {
            v += c(wide[r1], 0.0);
        }
        if r0 == k0 && r1 == k1 {
            v += small(r2, k2);
        }
        v
    });
    let (lambda, v) = solve::eigen(&a, 2, &config(60, 1e-10, 0.0)).expect("converges");
    assert!((lambda - c(-7.0, 0.0)).modulus() <= 1e-12);
    // Ground vector of the 2×2 block: (1, i)/√2, so v = (1, i) ⊗ e₁ ⊗ (1, i) / 2 up to a phase.
    let w = vector(&v);
    let overlap = [
        (2usize, C::one()),
        (3, i_unit()),
        (8, i_unit()),
        (9, -C::one()),
    ]
    .iter()
    .fold(C::zero(), |s, (i, x)| s + x.conjugate() * w[*i])
        * c(0.5, 0.0);
    assert!((overlap.modulus() - 1.0).abs() <= 1e-12);
}

#[test]
fn test_eigen_rank_limit_and_convergence_report() {
    let h = heisenberg(2, 0.6);
    // The singlet has bond 2.
    assert_eq!(
        solve::eigen(&h, 1, &config(20, 1e-9, 0.0)),
        Err(CausalTensorError::SweepDidNotConverge)
    );
    let (_, v) = solve::eigen(&h, 2, &config(20, 1e-9, 0.0)).expect("converges");
    assert_eq!(v.bond_dims(), vec![2]);
}

#[test]
fn test_eigen_single_site_is_a_direct_diagonalization() {
    let a = operator(&[2], &[2], |r, k| match (r, k) {
        (0, 1) => c(0.0, 2.0),
        (1, 0) => c(0.0, -2.0),
        _ => C::one(),
    });
    let (lambda, _) = solve::eigen(&a, 1, &config(1, 1e-13, 0.0)).expect("one step");
    assert!((lambda - c(-1.0, 0.0)).modulus() <= 1e-14);
}

// ---- tdvp -----------------------------------------------------------------------------------

/// `Σ_k h_k` with `h_k = −i·θ_k·diag(0, 1, …)` plus a rotation generator on the first two levels.
/// A product state evolves site by site; the two-site scheme is exact on it for any step.
#[test]
fn test_tdvp_is_exact_for_single_site_generators_at_large_steps() {
    // Generator [[0, −w], [w, 0]] rotates by the angle w·t.
    let w = [1.3, -0.7, 2.1];
    let rot = |k: usize, r: usize, s: usize| match (r, s) {
        (0, 1) => c(-w[k], 0.0),
        (1, 0) => c(w[k], 0.0),
        _ => C::zero(),
    };
    let dims = [2usize; 3];
    let bit = |x: usize, k: usize| x >> (2 - k) & 1;
    let a = operator(&dims, &dims, |r, s| {
        (0..3).fold(C::zero(), |acc, k| {
            if (0..3).all(|j| j == k || bit(r, j) == bit(s, j)) {
                acc + rot(k, bit(r, k), bit(s, k))
            } else {
                acc
            }
        })
    });
    let start = [
        [c(0.6, 0.0), c(0.0, 0.8)],
        [C::one(), c(0.5, -0.5)],
        [i_unit(), c(2.0, 0.0)],
    ];
    let x0 = state(&dims, |x| {
        (0..3).fold(C::one(), |p, k| p * start[k][bit(x, k)])
    });
    for t in [0.01, 0.5, 4.0] {
        let mut x = x0.clone();
        solve::tdvp_step(&a, &mut x, c(t, 0.0), &no_truncation()).expect("square");
        let want = (0..8)
            .map(|i| {
                (0..3).fold(C::one(), |p, k| {
                    let (s, co) = (w[k] * t).sin_cos();
                    let [u, v] = start[k];
                    let e = if bit(i, k) == 0 {
                        u * c(co, 0.0) - v * c(s, 0.0)
                    } else {
                        u * c(s, 0.0) + v * c(co, 0.0)
                    };
                    p * e
                })
            })
            .collect::<Vec<_>>();
        assert!(
            distance(&vector(&x), &want) <= 1e-12 * norm(&want),
            "t = {t}"
        );
    }
}

/// An infinite row sum cannot be scaled down, for one site and for two. The state is not touched.
#[test]
fn test_tdvp_refuses_a_generator_that_is_not_finite() {
    for dims in [vec![2usize], vec![2, 2]] {
        let n: usize = dims.iter().product();
        let a = operator(
            &dims,
            &dims,
            |r, s| {
                if r == s { c(1e200, 0.0) } else { C::zero() }
            },
        );
        let x0 = state(&dims, |i| c(1.0 + i as f64, 0.0));
        for t in [1e200, f64::INFINITY, f64::NAN] {
            let mut x = x0.clone();
            let refused = solve::tdvp_step(&a, &mut x, c(t, 0.0), &no_truncation());
            assert!(
                matches!(refused, Err(CausalTensorError::InvalidParameter(_))),
                "{n} states, t = {t}: {refused:?}"
            );
            assert_eq!(vector(&x), vector(&x0), "{n} states, t = {t}");
        }
    }
}

/// `exp(t·A)·x` by its Taylor series, with enough substeps that the series is accurate to rounding.
fn evolve<F: Fn(usize, usize) -> C>(f: F, x: &[C], t: C) -> Vec<C> {
    let steps = 64;
    let h = t * c(1.0 / steps as f64, 0.0);
    (0..steps).fold(x.to_vec(), |v, _| {
        let mut term = v.clone();
        let mut acc = v;
        for k in 1..20 {
            term = matvec(&f, term.len(), &term)
                .iter()
                .map(|z| *z * h * c(1.0 / k as f64, 0.0))
                .collect();
            for (a, b) in acc.iter_mut().zip(&term) {
                *a += *b;
            }
        }
        acc
    })
}

/// A Hamiltonian-type generator `−i·H` with `H` Hermitian and coupling all sites.
fn skew(r: usize, k: usize) -> C {
    let g = |p: usize, q: usize| ripple(5 * p + 3 * q + p * q, 0.4) * c(0.3, 0.0);
    g(r, k) - g(k, r).conjugate()
}

#[test]
fn test_tdvp_with_saturated_bonds_is_the_matrix_exponential() {
    check_exponential(&[2, 3]);
    check_exponential(&[2, 3, 2]);
}

/// With bonds as large as the unfoldings allow on both ends, every block spans the whole space.
fn check_exponential(dims: &[usize]) {
    let a = operator(dims, dims, skew);
    let x0 = state(dims, |i| ripple(i, 0.9));
    // Real and complex steps, below and above the scaling threshold of the exponential.
    for t in [c(0.01, 0.0), c(-0.2, 0.1), c(2.0, 0.0)] {
        let mut x = x0.clone();
        solve::tdvp_step(&a, &mut x, t, &no_truncation()).expect("square");
        let want = evolve(skew, &vector(&x0), t);
        assert!(distance(&vector(&x), &want) <= 1e-11 * norm(&want));
    }
}

#[test]
fn test_tdvp_single_site_is_the_matrix_exponential() {
    let a = operator(&[5], &[5], skew);
    let x0 = state(&[5], |i| ripple(i, 0.9));
    let mut x = x0.clone();
    solve::tdvp_step(&a, &mut x, c(0.7, 0.0), &no_truncation()).expect("square");
    let want = evolve(skew, &vector(&x0), c(0.7, 0.0));
    assert!(distance(&vector(&x), &want) <= 1e-12 * norm(&want));
}

/// Decay rates of very different size, the large one last: `exp` must be scaled by the largest row.
#[test]
fn test_tdvp_diagonal_generator_is_scaled_by_its_largest_row() {
    let rate = [0.0, 0.0, 0.0, 0.0, -30.0];
    let a = operator(
        &[5],
        &[5],
        |r, k| if r == k { c(rate[r], 0.0) } else { C::zero() },
    );
    let mut x = state(&[5], |i| c(1.0 + i as f64, 0.0));
    solve::tdvp_step(&a, &mut x, C::one(), &no_truncation()).expect("square");
    let v = vector(&x);
    for (i, z) in v.iter().enumerate() {
        let want = (1.0 + i as f64) * f64::exp(rate[i]);
        assert!((*z - c(want, 0.0)).modulus() <= 1e-12 * want, "entry {i}");
    }
}

/// A rotation by 0.4 in double-double arithmetic, accurate to its working precision.
#[test]
fn test_tdvp_exponential_reaches_double_double_precision() {
    let f = Float106::from;
    let core =
        CausalTensor::new(vec![f(0.0), f(-1.0), f(1.0), f(0.0)], vec![1, 2, 2, 1]).expect("core");
    let a = CausalTensorTrainOperator::from_cores(vec![core]).expect("unit bonds");
    let start = CausalTensor::new(vec![f(1.0), f(0.0)], vec![1, 2, 1]).expect("core");
    let mut x = CausalTensorTrain::from_cores(vec![start]).expect("unit bonds");
    let angle = f(0.4);
    let t = Truncation::by_bond(1).expect("valid");
    solve::tdvp_step(&a, &mut x, angle, &t).expect("square");
    let got = x.cores()[0].as_slice();
    assert!(Real::abs(got[0] - Real::cos(angle)) <= f(1e-29));
    assert!(Real::abs(got[1] - Real::sin(angle)) <= f(1e-29));
}

/// A nearest-neighbour generator maps a product state into the two-site tangent space, so the only
/// error of a step is that of the forward splitting, at most `O(dt²)`: halving the step divides it
/// by four or more.
/// The norm is conserved throughout.
#[test]
fn test_tdvp_step_error_is_at_least_second_order_from_a_product_state() {
    let dims = [2usize; 4];
    let a = heisenberg(4, 0.6).scale(-i_unit());
    let columns: Vec<Vec<C>> = (0..16)
        .map(|k| {
            let e = state(&dims, |i| if i == k { C::one() } else { C::zero() });
            vector(&a.apply(&e, &no_truncation()).expect("square"))
        })
        .collect();
    let x0 = CausalTensorTrain::from_cores(
        (0..4)
            .map(|k| {
                CausalTensor::new(vec![ripple(k, 0.9), ripple(k + 5, 0.2)], vec![1, 2, 1])
                    .expect("core")
            })
            .collect(),
    )
    .expect("unit bonds");
    let n0 = norm(&vector(&x0));
    let error = |dt: f64| {
        let mut x = x0.clone();
        solve::tdvp_step(&a, &mut x, c(dt, 0.0), &no_truncation()).expect("square");
        let v = vector(&x);
        assert!((norm(&v) - n0).abs() <= 1e-12 * n0);
        distance(&v, &evolve(|r, k| columns[k][r], &vector(&x0), c(dt, 0.0)))
    };
    let (coarse, fine) = (error(0.05), error(0.025));
    assert!(fine > 1e-9 * n0, "the splitting error is resolved");
    assert!(coarse >= 3.9 * fine, "ratio {}", coarse / fine);
}

#[test]
fn test_tdvp_grows_the_bond_and_honours_the_cap() {
    let dims = [2usize, 3, 2];
    let a = operator(&dims, &dims, skew);
    let product = CausalTensorTrain::<C>::ones(&dims);
    let mut free = product.clone();
    solve::tdvp_step(&a, &mut free, c(0.3, 0.0), &no_truncation()).expect("square");
    assert_eq!(free.bond_dims(), vec![2, 2]);
    let mut capped = product;
    let cap = Truncation::by_bond(1).expect("valid");
    solve::tdvp_step(&a, &mut capped, c(0.3, 0.0), &cap).expect("square");
    assert_eq!(capped.bond_dims(), vec![1, 1]);
}
