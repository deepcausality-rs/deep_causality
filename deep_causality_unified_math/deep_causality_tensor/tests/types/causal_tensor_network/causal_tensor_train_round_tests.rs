/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Truncation measured on a tensor whose singular values are known in closed form.
//!
//! `A[i,j,k] = Σ_r s_r · u_r(i) · v_r(j) · w_r(k)` with orthonormal families `u`, `v`, `w` has the
//! singular values `s` across every bond. Keeping `m` of them yields the partial sum over `r < m`,
//! with error `sqrt(Σ_{r ≥ m} s_r²)` (Eckart–Young at each bond). The families are columns of
//! discrete Fourier matrices, so the tensor is genuinely complex.

use core::f64::consts::TAU;
use deep_causality_algebra::ConjugateScalar;
use deep_causality_num::Zero;
use deep_causality_num_complex::Complex;
use deep_causality_tensor::{
    CanonicalForm, CausalTensor, CausalTensorTrain, TensorTrain, Truncation,
};

type C = Complex<f64>;

const DIMS: [usize; 3] = [4, 6, 5];
const S: [f64; 4] = [8.0, 4.0, 2.0, 1.0];

/// Relative rounding allowance of the SVD sweeps.
const TOL: f64 = 1e-12;

/// Column `r` of the unitary discrete Fourier matrix of size `n`.
fn fourier(n: usize, r: usize, i: usize) -> C {
    let a = TAU * (r * i) as f64 / n as f64;
    Complex::new(a.cos(), a.sin()) * Complex::new(1.0 / (n as f64).sqrt(), 0.0)
}

/// The partial sum over the leading `m` terms, scaled by `scale`.
fn partial(idx: &[usize], m: usize, scale: f64) -> C {
    (0..m).fold(C::zero(), |acc, r| {
        // Distinct column orders keep the three families from coinciding.
        acc + Complex::new(S[r] * scale, 0.0)
            * fourier(DIMS[0], r, idx[0])
            * fourier(DIMS[1], 5 - r, idx[1])
            * fourier(DIMS[2], (2 * r) % 5, idx[2])
    })
}

/// The full tensor as a train of bond 4 with non-orthogonal cores.
fn full_train(scale: f64) -> CausalTensorTrain<C> {
    let mut c0 = vec![C::zero(); 4 * 4];
    let mut c1 = vec![C::zero(); 4 * 6 * 4];
    let mut c2 = vec![C::zero(); 4 * 5];
    for r in 0..4 {
        for i in 0..4 {
            c0[i * 4 + r] = fourier(4, r, i) * Complex::new(S[r] * scale, 0.0);
        }
        for j in 0..6 {
            c1[(r * 6 + j) * 4 + r] = fourier(6, 5 - r, j) * Complex::new(0.0, 3.0);
        }
        for k in 0..5 {
            c2[r * 5 + k] = fourier(5, (2 * r) % 5, k) / Complex::new(0.0, 3.0);
        }
    }
    CausalTensorTrain::from_cores(vec![
        CausalTensor::new(c0, vec![1, 4, 4]).expect("core"),
        CausalTensor::new(c1, vec![4, 6, 4]).expect("core"),
        CausalTensor::new(c2, vec![4, 5, 1]).expect("core"),
    ])
    .expect("bonds agree")
}

fn full_dense(scale: f64) -> CausalTensor<C> {
    CausalTensor::from_shape_fn(&DIMS, |i| partial(i, 4, scale))
}

/// `sqrt(Σ_{r ≥ m} s_r²)`.
fn tail(m: usize) -> f64 {
    S[m..].iter().map(|s| s * s).sum::<f64>().sqrt()
}

/// `got` is the partial sum of the leading `m` terms with bonds `m`, and misses the full tensor by
/// exactly the discarded singular values.
fn assert_kept(got: &CausalTensorTrain<C>, m: usize, scale: f64) {
    assert_eq!(got.bond_dims(), vec![m, m]);
    assert_eq!(got.phys_dims(), &DIMS);
    let dense = got.to_dense().expect("small tensor");
    let want = CausalTensor::from_shape_fn(&DIMS, |i| partial(i, m, scale));
    let full = full_dense(scale);
    let mut err = 0.0;
    for ((g, w), f) in dense
        .as_slice()
        .iter()
        .zip(want.as_slice())
        .zip(full.as_slice())
    {
        assert!(
            (*g - *w).modulus() <= TOL * S[0] * scale,
            "kept {m} at {scale:e}"
        );
        let e = (*g - *f).modulus() / scale;
        err += e * e;
    }
    assert!((err.sqrt() - tail(m)).abs() <= TOL * S[0]);
}

/// Relative and absolute thresholds a factor `1 ± 1e-6` either side of each singular value.
fn policies(scale: f64) -> Vec<(usize, Truncation<f64>)> {
    let up = 1.0 + 1e-6;
    let down = 1.0 - 1e-6;
    let mut p = Vec::new();
    for m in 1..=4 {
        p.push((m, Truncation::by_bond(m).expect("valid")));
        p.push((
            m,
            Truncation::by_tol(S[m - 1] / S[0] * down).expect("valid"),
        ));
        p.push((
            m,
            Truncation::new(9, 0.0, S[m - 1] * scale * down).expect("valid"),
        ));
        if m < 4 {
            p.push((m, Truncation::by_tol(S[m] / S[0] * up).expect("valid")));
            p.push((
                m,
                Truncation::new(9, 0.0, S[m] * scale * up).expect("valid"),
            ));
        }
    }
    p.push((4, Truncation::new(5, 1e-10, 0.0).expect("valid")));
    p
}

#[test]
fn test_round_and_from_dense_discard_exactly_the_gated_singular_values() {
    let (x, d) = (full_train(1.0), full_dense(1.0));
    for (m, t) in policies(1.0) {
        let r = x.round(&t).expect("round");
        assert_eq!(r.canonical_form(), CanonicalForm::Mixed(0));
        assert_kept(&r, m, 1.0);
        assert_kept(
            &CausalTensorTrain::from_dense(&d, &t).expect("tt-svd"),
            m,
            1.0,
        );
    }
}

#[test]
fn test_round_is_scale_free() {
    for scale in [1e-150, 1e-100, 1e100, 1e150] {
        for (m, t) in policies(scale) {
            assert_kept(&full_train(scale).round(&t).expect("round"), m, scale);
        }
    }
}

#[test]
fn test_rounded_binary_operations_truncate_the_exact_result() {
    let x = full_train(1.0);
    let ones = CausalTensorTrain::<C>::ones(&DIMS);
    let t = Truncation::by_bond(2).expect("valid");
    let half = x.scale(Complex::new(0.5, 0.0));
    assert_kept(&half.add_rounded(&half, &t).expect("add"), 2, 1.0);
    assert_kept(&x.hadamard_rounded(&ones, &t).expect("hadamard"), 2, 1.0);
    assert_kept(&ones.hadamard_rounded(&x, &t).expect("hadamard"), 2, 1.0);
}

/// Each lossless sweep recovers the true rank from an inflated representation.
#[test]
fn test_round_recovers_the_rank_of_a_redundant_sum() {
    let x = full_train(1.0);
    let y = x.scale(Complex::new(0.0, 1.0));
    let inflated = x
        .add(&y)
        .expect("add")
        .add(&y.scale(-Complex::new(1.0, 0.0)));
    let inflated = inflated.expect("add");
    assert_eq!(inflated.bond_dims(), vec![12, 12]);
    let t = Truncation::by_tol(1e-10).expect("valid");
    assert_kept(&inflated.round(&t).expect("round"), 4, 1.0);
}

#[test]
fn test_round_of_zero_is_zero_with_unit_bonds() {
    let z = full_train(1.0).scale(C::zero());
    for t in [
        Truncation::by_tol(1e-10).expect("valid"),
        Truncation::by_tol(1e-10).expect("valid").randomized(2, 7),
        Truncation::new(4, 0.0, 1e-10).expect("valid"),
    ] {
        let r = z.round(&t).expect("round");
        assert!(
            r.to_dense()
                .expect("small")
                .as_slice()
                .iter()
                .all(|v| *v == C::zero())
        );
        assert_eq!(r.phys_dims(), &DIMS);
    }
    let r = z
        .round(&Truncation::new(4, 0.0, 1e-10).expect("valid"))
        .expect("round");
    assert_eq!(r.bond_dims(), vec![1, 1]);
}

/// The randomized strategy applies the same gates. Discarding nothing is exact; with a cap the
/// result is a train of the capped bond whose error is within a small factor of the optimum
/// (Halko, Martinsson, Tropp, SIAM Rev. 53(2), 2011, Thm. 10.5).
#[test]
fn test_randomized_round_matches_the_gates() {
    let x = full_train(1.0);
    let inflated = x
        .add(&x)
        .expect("add")
        .add(&x.scale(Complex::new(-1.0, 0.0)))
        .expect("add");
    let full = full_dense(1.0);
    for seed in 0..8u64 {
        for oversample in [0usize, 1, 3, 9] {
            let t = Truncation::by_tol(1e-8)
                .expect("valid")
                .randomized(oversample, seed);
            assert_kept_loosely(&inflated.round(&t).expect("round"), 4, 1e-9, &full);
        }
        for m in 1..4 {
            let t = Truncation::by_bond(m).expect("valid").randomized(8, seed);
            assert_kept_loosely(&inflated.round(&t).expect("round"), m, 1.0 + 1e-9, &full);
        }
    }
}

/// On a tensor with a flat spectrum a narrow sketch misses part of the leading range, so the result
/// depends on the seed while remaining reproducible from it. Two extra sketch columns keep the
/// error within a factor 1.5 of the deterministic truncation, which is itself optimal per bond.
#[test]
fn test_randomized_round_of_a_flat_spectrum() {
    let x = CausalTensorTrain::<f64>::random_seeded(&[6, 7, 8, 5], 6, 3);
    let dense = x.to_dense().expect("small");
    let cap = Truncation::by_bond(3).expect("valid");
    let error = |t: &CausalTensorTrain<f64>| {
        t.to_dense()
            .expect("small")
            .as_slice()
            .iter()
            .zip(dense.as_slice())
            .map(|(a, b)| (a - b) * (a - b))
            .sum::<f64>()
            .sqrt()
    };
    let best = error(&x.round(&cap).expect("round"));
    let run = |seed| x.round(&cap.randomized(2, seed)).expect("round");
    let errors: Vec<f64> = (0..12).map(|s| error(&run(s))).collect();
    for (s, e) in errors.iter().enumerate() {
        assert_eq!(run(s as u64).bond_dims(), vec![3, 3, 3]);
        assert_eq!(run(s as u64), run(s as u64));
        assert!(
            *e >= 0.95 * best && *e <= 1.5 * best,
            "seed {s}: {e} vs {best}"
        );
        for other in &errors[..s] {
            assert!((e - other).abs() > 1e-9 * best, "seed {s} repeats a sketch");
        }
    }
}

/// The sketch must be weighted by the tensor to its right. Here the singular values fall by 1e3
/// each and sit entirely in the last core, so a sketch blind to that core would mix the leading
/// direction with the others and miss by order one instead of by the discarded 1e-3.
#[test]
fn test_randomized_round_weights_the_sketch_by_the_remaining_cores() {
    let decay = [1.0, 1e-3, 1e-6, 1e-9];
    // The first extent exceeds the sketch width, so the first basis cannot span the whole space.
    let (n0, n1, n2) = (7, 13, 5);
    let core = |shape: &[usize], f: &dyn Fn(&[usize]) -> C| CausalTensor::from_shape_fn(shape, f);
    let x = CausalTensorTrain::from_cores(vec![
        core(&[1, n0, 4], &|i| fourier(n0, i[2], i[1])),
        core(&[4, n1, 4], &|i| {
            if i[0] == i[2] {
                fourier(n1, 5 - i[0], i[1])
            } else {
                C::zero()
            }
        }),
        core(&[4, n2, 1], &|i| {
            fourier(n2, i[0], i[1]) * Complex::new(decay[i[0]], 0.0)
        }),
    ])
    .expect("bonds agree");
    let full = x.to_dense().expect("small");
    let cap = Truncation::by_bond(1).expect("valid");
    for seed in 0..20 {
        let r = x.round(&cap.randomized(2, seed)).expect("round");
        assert_eq!(r.bond_dims(), vec![1, 1]);
        let err = r
            .to_dense()
            .expect("small")
            .as_slice()
            .iter()
            .zip(full.as_slice())
            .map(|(a, b)| (*a - *b).modulus_squared())
            .sum::<f64>()
            .sqrt();
        assert!(
            (1e-3 * (1.0 - 1e-6)..=1e-2).contains(&err),
            "seed {seed}: {err:e}"
        );
    }
}

fn assert_kept_loosely(got: &CausalTensorTrain<C>, m: usize, factor: f64, full: &CausalTensor<C>) {
    assert_eq!(got.bond_dims(), vec![m, m]);
    assert_eq!(got.canonical_form(), CanonicalForm::Mixed(0));
    let err = got
        .to_dense()
        .expect("small")
        .as_slice()
        .iter()
        .zip(full.as_slice())
        .map(|(a, b)| (*a - *b).modulus_squared())
        .sum::<f64>()
        .sqrt();
    let bound = if m == 4 {
        factor * S[0]
    } else {
        // A sketch wider than the rank 4 of the tensor captures its whole range.
        factor * tail(m)
    };
    assert!(err <= bound, "error {err:e} above {bound:e} at rank {m}");
}
