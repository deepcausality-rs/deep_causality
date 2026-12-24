/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Every operator action checked against the matrix it represents.
//!
//! The reference entry is the defining bond-path sum
//! `M[o, i] = Σ_g Π_k W_k[g_k, o_k, i_k, g_{k+1}]`. The operators are complex, rectangular on every
//! site and have distinct bond dimensions, so exchanged legs, sites or factors change the answer.

use deep_causality_algebra::ConjugateScalar;
use deep_causality_haft::EndoArrow;
use deep_causality_num::{One, Zero};
use deep_causality_num_complex::Complex;
use deep_causality_tensor::{
    CausalTensor, CausalTensorError, CausalTensorTrain, CausalTensorTrainOperator, TensorTrain,
    TensorTrainOperator, Truncation,
};

type C = Complex<f64>;

/// Rounding allowance relative to the largest reference entry.
const TOL: f64 = 1e-12;

const OUT: [usize; 3] = [2, 1, 3];
const MID: [usize; 3] = [3, 2, 2];
const IN: [usize; 3] = [2, 4, 3];

fn values(n: usize, seed: f64) -> Vec<C> {
    (0..n)
        .map(|i| {
            let t = i as f64;
            Complex::new((1.7 * t + seed).sin(), (0.9 * t * t - seed).cos())
        })
        .collect()
}

fn no_truncation() -> Truncation<f64> {
    Truncation::by_bond(usize::MAX).expect("positive bond")
}

fn operator(
    out: &[usize],
    inp: &[usize],
    bonds: &[usize],
    seed: f64,
) -> CausalTensorTrainOperator<C> {
    let d = out.len();
    let cores = (0..d)
        .map(|k| {
            let l = if k == 0 { 1 } else { bonds[k - 1] };
            let r = if k + 1 == d { 1 } else { bonds[k] };
            let shape = vec![l, out[k], inp[k], r];
            CausalTensor::new(values(shape.iter().product(), seed + k as f64), shape)
                .expect("core shape")
        })
        .collect();
    CausalTensorTrainOperator::from_cores(cores).expect("bonds agree")
}

fn state(dims: &[usize], bonds: &[usize], seed: f64) -> CausalTensorTrain<C> {
    let d = dims.len();
    let cores = (0..d)
        .map(|k| {
            let l = if k == 0 { 1 } else { bonds[k - 1] };
            let r = if k + 1 == d { 1 } else { bonds[k] };
            CausalTensor::new(
                values(l * dims[k] * r, seed + k as f64),
                vec![l, dims[k], r],
            )
            .expect("core shape")
        })
        .collect();
    CausalTensorTrain::from_cores(cores).expect("bonds agree")
}

/// The sum over all bond paths of `M[o, i]` from site `k` with incoming bond index `g`.
fn path_sum(w: &[CausalTensor<C>], o: &[usize], i: &[usize], k: usize, g: usize) -> C {
    if k == w.len() {
        return C::one();
    }
    let s = w[k].shape();
    (0..s[3])
        .map(|h| {
            let at = g * s[1] * s[2] * s[3] + o[k] * s[2] * s[3] + i[k] * s[3] + h;
            w[k].as_slice()[at] * path_sum(w, o, i, k + 1, h)
        })
        .fold(C::zero(), |a, b| a + b)
}

fn entry(m: &CausalTensorTrainOperator<C>, o: &[usize], i: &[usize]) -> C {
    path_sum(m.cores(), o, i, 0, 0)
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

fn sum<I: Iterator<Item = C>>(it: I) -> C {
    it.fold(C::zero(), |a, b| a + b)
}

/// `got` is the operator `out ← inp` with entries `want(o, i)`, through both its cores and the
/// site-interleaved dense layout.
fn assert_operator<F: Fn(&[usize], &[usize]) -> C>(
    got: &CausalTensorTrainOperator<C>,
    out: &[usize],
    inp: &[usize],
    want: F,
) {
    assert_eq!((got.out_dims(), got.in_dims()), (out, inp));
    let (os, is) = (indices(out), indices(inp));
    let scale = os
        .iter()
        .flat_map(|o| is.iter().map(|i| want(o, i).modulus()).collect::<Vec<_>>())
        .fold(0.0, f64::max);
    let dense = got.to_dense().expect("small operator");
    let layout: Vec<usize> = out.iter().zip(inp).flat_map(|(&o, &i)| [o, i]).collect();
    assert_eq!(dense.shape(), layout.as_slice());
    for o in &os {
        for i in &is {
            let w = want(o, i);
            let at: Vec<usize> = o.iter().zip(i).flat_map(|(&a, &b)| [a, b]).collect();
            let d = *dense.get(&at).expect("in range");
            assert!((d - w).modulus() <= TOL * scale, "dense at {o:?},{i:?}");
            assert!((entry(got, o, i) - w).modulus() <= TOL * scale);
        }
    }
}

fn assert_state<F: Fn(&[usize]) -> C>(got: &CausalTensorTrain<C>, dims: &[usize], want: F) {
    assert_eq!(got.phys_dims(), dims);
    let all = indices(dims);
    let scale = all.iter().map(|i| want(i).modulus()).fold(0.0, f64::max);
    for i in &all {
        let g = got.eval(i).expect("in range");
        assert!((g - want(i)).modulus() <= TOL * scale, "state at {i:?}");
    }
}

#[test]
fn test_getters_and_dense_layout() {
    let m = operator(&OUT, &IN, &[2, 4], 0.3);
    assert_eq!(m.order(), 3);
    assert_eq!(m.bond_dims(), vec![2, 4]);
    assert_eq!(m.max_bond(), 4);
    assert_eq!(m.cores()[1].shape(), &[2, 1, 4, 4]);
    assert_operator(&m, &OUT, &IN, |o, i| entry(&m, o, i));

    let single = operator(&[2], &[3], &[], 0.3);
    assert_eq!(single.max_bond(), 1);
    assert!(single.bond_dims().is_empty());
}

#[test]
fn test_apply_is_the_matrix_vector_product() {
    let m = operator(&OUT, &IN, &[2, 4], 0.3);
    let x = state(&IN, &[3, 2], 1.8);
    let y = m.apply(&x, &no_truncation()).expect("matching dims");
    assert_state(&y, &OUT, |o| {
        sum(indices(&IN)
            .iter()
            .map(|i| entry(&m, o, i) * x.eval(i).expect("in range")))
    });
}

#[test]
fn test_apply_rounds_to_the_given_truncation() {
    let m = operator(&[3, 3], &[3, 3], &[3], 0.3);
    let x = state(&[3, 3], &[3], 1.8);
    let cap = Truncation::by_bond(2).expect("valid");
    let exact = m.apply(&x, &no_truncation()).expect("matching dims");
    assert_eq!(exact.bond_dims(), vec![3]);
    let y = m.apply(&x, &cap).expect("matching dims");
    assert_eq!(y.bond_dims(), vec![2]);
    assert_eq!(y, exact_core_product(&m, &x).round(&cap).expect("round"));
}

/// `M·x` with bonds multiplied and no rounding, assembled entry by entry.
fn exact_core_product(
    m: &CausalTensorTrainOperator<C>,
    x: &CausalTensorTrain<C>,
) -> CausalTensorTrain<C> {
    let cores = m
        .cores()
        .iter()
        .zip(x.cores())
        .map(|(w, g)| {
            let (ws, gs) = (w.shape(), g.shape());
            CausalTensor::from_shape_fn(&[ws[0] * gs[0], ws[1], ws[3] * gs[2]], |t| {
                sum((0..ws[2]).map(|i| {
                    *w.get(&[t[0] / gs[0], t[1], i, t[2] / gs[2]]).expect("w")
                        * *g.get(&[t[0] % gs[0], i, t[2] % gs[2]]).expect("g")
                }))
            })
        })
        .collect();
    CausalTensorTrain::from_cores(cores).expect("bonds agree")
}

#[test]
fn test_compose_is_the_matrix_product_in_order() {
    let m = operator(&OUT, &MID, &[2, 3], 0.3);
    let n = operator(&MID, &IN, &[3, 2], 2.2);
    let mn = m.compose(&n, &no_truncation()).expect("matching dims");
    assert_operator(&mn, &OUT, &IN, |o, i| {
        sum(indices(&MID)
            .iter()
            .map(|k| entry(&m, o, k) * entry(&n, k, i)))
    });
    assert_eq!(
        n.compose(&m, &no_truncation()),
        Err(CausalTensorError::ShapeMismatch)
    );
}

#[test]
fn test_compose_of_non_commuting_operators_keeps_the_order() {
    let a = operator(&[2, 3], &[2, 3], &[2], 0.3);
    let b = operator(&[2, 3], &[2, 3], &[3], 2.2);
    let t = no_truncation();
    let product = |p: &CausalTensorTrainOperator<C>, q: &CausalTensorTrainOperator<C>| {
        assert_operator(
            &p.compose(q, &t).expect("square"),
            &[2, 3],
            &[2, 3],
            |o, i| {
                sum(indices(&[2, 3])
                    .iter()
                    .map(|k| entry(p, o, k) * entry(q, k, i)))
            },
        );
    };
    product(&a, &b);
    product(&b, &a);
}

#[test]
fn test_identity_is_neutral_on_both_sides() {
    let m = operator(&OUT, &IN, &[2, 4], 0.3);
    let t = no_truncation();
    let left = CausalTensorTrainOperator::<C>::identity(&OUT);
    let right = CausalTensorTrainOperator::<C>::identity(&IN);
    assert_operator(
        &right,
        &IN,
        &IN,
        |o, i| {
            if o == i { C::one() } else { C::zero() }
        },
    );
    for p in [left.compose(&m, &t), m.compose(&right, &t)] {
        assert_operator(&p.expect("matching dims"), &OUT, &IN, |o, i| {
            entry(&m, o, i)
        });
    }
}

/// `transpose` exchanges the legs without conjugating, so it is the adjoint of the bilinear
/// pairing, and it reverses products.
#[test]
fn test_transpose_swaps_legs_without_conjugation() {
    let m = operator(&OUT, &MID, &[2, 3], 0.3);
    let n = operator(&MID, &IN, &[3, 2], 2.2);
    let t = no_truncation();
    let mt = m.transpose();
    assert_eq!(mt.bond_dims(), m.bond_dims());
    assert_operator(&mt, &MID, &OUT, |o, i| entry(&m, i, o));
    assert_eq!(mt.transpose(), m);

    let lhs = m.compose(&n, &t).expect("matching dims").transpose();
    let rhs = n.transpose().compose(&mt, &t).expect("matching dims");
    assert_operator(&lhs, &IN, &OUT, |o, i| entry(&rhs, o, i));
}

#[test]
fn test_linear_combinations_are_entrywise() {
    let a = operator(&OUT, &IN, &[2, 4], 0.3);
    let b = operator(&OUT, &IN, &[3, 2], 1.4);
    let s = Complex::new(0.4, -1.9);
    let total = a.add(&b).expect("same dims");
    assert_eq!(total.bond_dims(), vec![5, 6]);
    assert_operator(&total, &OUT, &IN, |o, i| entry(&a, o, i) + entry(&b, o, i));
    assert_operator(&a.sub(&b).expect("same dims"), &OUT, &IN, |o, i| {
        entry(&a, o, i) - entry(&b, o, i)
    });
    assert_operator(&a.scale(s), &OUT, &IN, |o, i| s * entry(&a, o, i));
    assert_operator(&a.neg(), &OUT, &IN, |o, i| -entry(&a, o, i));
}

/// The combined site extents of the two operators agree, their leg split does not.
#[test]
fn test_add_and_sub_compare_both_legs() {
    let a = operator(&[2, 3], &[3, 2], &[2], 0.3);
    let transposed = a.transpose();
    let same_out = operator(&[2, 3], &[3, 1], &[2], 0.3);
    let same_in = operator(&[2, 1], &[3, 2], &[2], 0.3);
    for other in [&transposed, &same_out, &same_in] {
        assert_eq!(a.add(other), Err(CausalTensorError::ShapeMismatch));
        assert_eq!(a.sub(other), Err(CausalTensorError::ShapeMismatch));
    }
}

#[test]
fn test_round_recovers_the_bond_of_a_redundant_sum() {
    let a = operator(&[2, 3], &[3, 2], &[2], 0.3);
    let twice = a.add(&a).expect("same dims");
    let t = Truncation::by_tol(1e-10).expect("valid");
    let r = twice.round(&t).expect("round");
    assert_eq!(r.bond_dims(), vec![2]);
    assert_operator(&r, &[2, 3], &[3, 2], |o, i| {
        Complex::new(2.0, 0.0) * entry(&a, o, i)
    });
    assert_eq!(
        twice
            .round(&Truncation::by_bond(1).expect("valid"))
            .expect("round")
            .bond_dims(),
        vec![1]
    );
}

#[test]
fn test_from_dense_reads_the_interleaved_layout() {
    let f = |t: &[usize]| {
        Complex::new(
            (t[0] * 1000 + t[1] * 100 + t[2] * 10 + t[3]) as f64,
            (t[1] * t[2]) as f64 - 2.0,
        )
    };
    // [o0, i0, o1, i1]
    let dense = CausalTensor::from_shape_fn(&[2, 3, 4, 2], f);
    let m = CausalTensorTrainOperator::from_dense(&dense, &[2, 4], &[3, 2], &no_truncation())
        .expect("matching layout");
    assert_operator(&m, &[2, 4], &[3, 2], |o, i| f(&[o[0], i[0], o[1], i[1]]));

    let t = no_truncation();
    for (out, inp) in [
        (&[4usize, 2] as &[usize], &[3usize, 2] as &[usize]),
        (&[2, 4], &[2, 3]),
        // A surplus extent on one leg, although the paired extents fit the layout.
        (&[2, 4, 9], &[3, 2]),
        (&[2, 4], &[3]),
        (&[], &[]),
    ] {
        assert_eq!(
            CausalTensorTrainOperator::from_dense(&dense, out, inp, &t),
            Err(CausalTensorError::ShapeMismatch)
        );
    }
}

#[test]
fn test_from_cores_error_variants() {
    let build = |shapes: &[&[usize]]| {
        CausalTensorTrainOperator::<C>::from_cores(
            shapes
                .iter()
                .map(|s| {
                    CausalTensor::new(values(s.iter().product(), 0.0), s.to_vec()).expect("core")
                })
                .collect(),
        )
    };
    assert!(build(&[&[1, 2, 3, 2], &[2, 3, 1, 1]]).is_ok());
    assert_eq!(build(&[]), Err(CausalTensorError::EmptyTensor));
    assert_eq!(build(&[&[1, 2, 0, 1]]), Err(CausalTensorError::EmptyTensor));
    assert_eq!(
        build(&[&[1, 2, 1]]),
        Err(CausalTensorError::DimensionMismatch)
    );
    for bad in [
        vec![&[2usize, 2, 1, 1] as &[usize]],
        vec![&[1, 2, 1, 2]],
        vec![&[2, 2, 2, 3], &[3, 2, 2, 1]],
        vec![&[1, 2, 2, 3], &[3, 2, 2, 2]],
        vec![&[1, 2, 2, 3], &[2, 2, 2, 1]],
    ] {
        assert_eq!(build(&bad), Err(CausalTensorError::BondDimensionMismatch));
    }
}

#[test]
fn test_apply_compares_against_the_input_leg() {
    let m = operator(&[2, 3], &[3, 2], &[2], 0.3);
    assert_eq!(
        m.apply(&state(&[2, 3], &[2], 0.1), &no_truncation()),
        Err(CausalTensorError::ShapeMismatch)
    );
}

/// The policy starts as a no-op, survives every derivation from an operator, and is what
/// `Arrow::run` rounds with.
#[test]
fn test_rounding_policy_is_carried_and_used_by_run() {
    let plain = operator(&[3, 3], &[3, 3], &[3], 0.3);
    assert_eq!(plain.round_policy(), &no_truncation());
    let cap = Truncation::by_bond(2).expect("valid");
    let m = plain.clone().with_rounding(cap);
    let t = no_truncation();
    for derived in [
        m.clone(),
        m.transpose(),
        m.scale(Complex::new(2.0, 0.0)),
        m.add(&plain).expect("same dims"),
        m.round(&t).expect("round"),
        m.compose(&plain, &t).expect("square"),
    ] {
        assert_eq!(derived.round_policy(), &cap);
    }

    let run = deep_causality_haft::Arrow::run;
    let x = state(&[3, 3], &[3], 1.8);
    assert_eq!(
        run(&plain, x.clone()),
        plain.apply(&x, &t).expect("matching dims")
    );
    let once = run(&m, x.clone());
    assert_eq!(once.bond_dims(), vec![2]);
    assert_eq!(once, m.apply(&x, &cap).expect("matching dims"));
    assert_eq!(m.iterate_n(x, 2), run(&m, once));
}

#[test]
fn test_debug_names_every_field() {
    let s = format!("{:?}", operator(&[2], &[3], &[], 0.3));
    for part in [
        "CausalTensorTrainOperator",
        "cores: ",
        "out_dims: [2]",
        "in_dims: [3]",
        "round_policy: Truncation",
    ] {
        assert!(s.contains(part), "{part} missing from {s}");
    }
}
