/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Every tensor-train operation checked against the tensor it represents.
//!
//! The reference value of an entry is the defining sum over all bond paths,
//! `A[i] = Σ_g Π_k G_k[g_k, i_k, g_{k+1}]`, evaluated by plain index loops. The fixtures are
//! genuinely complex, have pairwise distinct bond dimensions, and include a site of extent 1.

use deep_causality_algebra::ConjugateScalar;
use deep_causality_num::{One, Zero};
use deep_causality_num_complex::Complex;
use deep_causality_tensor::{
    CanonicalForm, CausalTensor, CausalTensorError, CausalTensorTrain, TensorTrain, Truncation,
};

type C = Complex<f64>;

/// Rounding allowance relative to the magnitude of the reference value: the fixtures sum a few
/// hundred products of order one.
const TOL: f64 = 1e-12;

const DIMS: [usize; 4] = [3, 1, 2, 4];

fn c(re: f64, im: f64) -> C {
    Complex::new(re, im)
}

fn core(shape: [usize; 3], seed: f64) -> CausalTensor<C> {
    let data = (0..shape.iter().product::<usize>())
        .map(|i| {
            let t = i as f64;
            c((1.3 * t + seed).sin(), (0.7 * t * t - seed).cos())
        })
        .collect();
    CausalTensor::new(data, shape.to_vec()).expect("core shape")
}

/// A complex train with the given physical and interior bond dimensions.
fn train(dims: &[usize], bonds: &[usize], seed: f64) -> CausalTensorTrain<C> {
    let d = dims.len();
    assert_eq!(bonds.len() + 1, d);
    let cores = (0..d)
        .map(|k| {
            let l = if k == 0 { 1 } else { bonds[k - 1] };
            let r = if k + 1 == d { 1 } else { bonds[k] };
            core([l, dims[k], r], seed + k as f64)
        })
        .collect();
    CausalTensorTrain::from_cores(cores).expect("bonds agree")
}

fn x_train() -> CausalTensorTrain<C> {
    train(&DIMS, &[2, 3, 2], 0.4)
}

fn y_train() -> CausalTensorTrain<C> {
    train(&DIMS, &[3, 2, 4], 2.9)
}

/// The sum over all bond paths from site `k` with incoming bond index `g`.
fn path_sum(cores: &[CausalTensor<C>], idx: &[usize], k: usize, g: usize) -> C {
    if k == cores.len() {
        return C::one();
    }
    let s = cores[k].shape();
    let mut acc = C::zero();
    for h in 0..s[2] {
        let entry = cores[k].as_slice()[g * s[1] * s[2] + idx[k] * s[2] + h];
        acc += entry * path_sum(cores, idx, k + 1, h);
    }
    acc
}

fn entry(t: &CausalTensorTrain<C>, idx: &[usize]) -> C {
    path_sum(t.cores(), idx, 0, 0)
}

/// All multi-indices over `dims` in row-major order.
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

fn assert_near(got: C, want: C, scale: f64, what: &str) {
    assert!(
        (got - want).modulus() <= TOL * scale,
        "{what}: got {got:?}, want {want:?}"
    );
}

/// `got` represents the tensor `want(idx)` at every index, through both `eval` and `to_dense`.
fn assert_represents<F: Fn(&[usize]) -> C>(got: &CausalTensorTrain<C>, dims: &[usize], want: F) {
    assert_eq!(got.phys_dims(), dims);
    let all = indices(dims);
    let scale = all.iter().map(|i| want(i).modulus()).fold(0.0, f64::max);
    let dense = got.to_dense().expect("small tensor");
    assert_eq!(dense.shape(), dims);
    assert_eq!(dense.as_slice().len(), all.len());
    for (flat, idx) in all.iter().enumerate() {
        assert_near(dense.as_slice()[flat], want(idx), scale, "to_dense");
        assert_near(got.eval(idx).expect("in range"), want(idx), scale, "eval");
    }
}

fn no_truncation() -> Truncation<f64> {
    Truncation::by_bond(usize::MAX).expect("positive bond")
}

// ---- representation -------------------------------------------------------------------------

#[test]
fn test_to_dense_and_eval_are_the_bond_path_sum() {
    let x = x_train();
    assert_represents(&x, &DIMS, |i| entry(&x, i));
}

#[test]
fn test_getters_report_the_core_structure() {
    let x = x_train();
    assert_eq!(x.order(), 4);
    assert_eq!(x.phys_dims(), &DIMS);
    assert_eq!(x.bond_dims(), vec![2, 3, 2]);
    assert_eq!(x.max_bond(), 3);
    assert_eq!(x.cores().len(), 4);
    assert_eq!(x.cores()[2].shape(), &[3, 2, 2]);
    assert_eq!(x.canonical_form(), CanonicalForm::None);
    assert_eq!(CausalTensorTrain::<C>::ones(&[5]).max_bond(), 1);
    assert!(CausalTensorTrain::<C>::ones(&[5]).bond_dims().is_empty());
}

#[test]
fn test_eval_bounds_are_exact() {
    let x = x_train();
    assert!(x.eval(&[2, 0, 1, 3]).is_ok());
    for bad in [[3, 0, 0, 0], [0, 1, 0, 0], [0, 0, 2, 0], [0, 0, 0, 4]] {
        assert_eq!(x.eval(&bad), Err(CausalTensorError::IndexOutOfBounds));
    }
    assert_eq!(
        x.eval(&[0, 0, 0]),
        Err(CausalTensorError::DimensionMismatch)
    );
    assert_eq!(
        x.eval(&[0, 0, 0, 0, 0]),
        Err(CausalTensorError::DimensionMismatch)
    );
}

#[test]
fn test_zeros_and_ones_are_exact() {
    assert_represents(&CausalTensorTrain::ones(&DIMS), &DIMS, |_| C::one());
    let z = CausalTensorTrain::<C>::zeros(&DIMS);
    assert!(
        z.to_dense()
            .expect("small")
            .as_slice()
            .iter()
            .all(|v| *v == C::zero())
    );
    assert_eq!(z.bond_dims(), vec![1, 1, 1]);
}

// ---- inner product and norm -----------------------------------------------------------------

#[test]
fn test_inner_conjugates_the_first_argument_only() {
    let (x, y) = (x_train(), y_train());
    let want = indices(&DIMS)
        .iter()
        .map(|i| entry(&x, i).conjugate() * entry(&y, i))
        .fold(C::zero(), |a, b| a + b);
    let got = x.inner(&y).expect("same dims");
    let scale = x.norm().expect("norm").re() * y.norm().expect("norm").re();
    assert_near(got, want, scale, "inner");
    // The fixture separates ⟨x|y⟩ from ⟨y|x⟩ and from the bilinear pairing.
    assert!(want.im().abs() > 1e-3 * scale);

    // ⟨y|x⟩ = conj⟨x|y⟩, and scalars leave the bra conjugated and the ket unchanged.
    assert_near(
        y.inner(&x).expect("same dims"),
        got.conjugate(),
        scale,
        "hermitian symmetry",
    );
    let s = c(0.3, -1.2);
    assert_near(
        x.scale(s).inner(&y).expect("same dims"),
        s.conjugate() * got,
        2.0 * scale,
        "antilinear bra",
    );
    assert_near(
        x.inner(&y.scale(s)).expect("same dims"),
        s * got,
        2.0 * scale,
        "linear ket",
    );
}

#[test]
fn test_norm_is_the_frobenius_norm() {
    let x = x_train();
    let want = indices(&DIMS)
        .iter()
        .map(|i| entry(&x, i).modulus_squared())
        .sum::<f64>()
        .sqrt();
    let got = x.norm().expect("norm");
    assert_eq!(got.im(), 0.0);
    assert!((got.re() - want).abs() <= TOL * want);
}

#[test]
fn test_norm_is_homogeneous_beyond_the_range_of_its_square() {
    let x = x_train();
    let n = x.norm().expect("norm").re();
    for s in [1e-300, 1e-200, 1e-150, 1e-20, 1e20, 1e150, 1e200, 1e300] {
        let got = x.scale(c(0.0, s)).norm().expect("norm").re();
        assert!(
            (got / s - n).abs() <= TOL * n,
            "norm at scale {s:e}: {got:e}"
        );
    }
    let z = CausalTensorTrain::<C>::zeros(&DIMS);
    assert_eq!(z.norm().expect("norm"), C::zero());
}

// ---- elementwise algebra --------------------------------------------------------------------

#[test]
fn test_add_is_elementwise_and_bonds_add() {
    let (x, y) = (x_train(), y_train());
    let s = x.add(&y).expect("same dims");
    assert_eq!(s.bond_dims(), vec![5, 5, 6]);
    assert_represents(&s, &DIMS, |i| entry(&x, i) + entry(&y, i));
}

#[test]
fn test_hadamard_is_elementwise_and_bonds_multiply() {
    let (x, y) = (x_train(), y_train());
    let h = x.hadamard(&y).expect("same dims");
    assert_eq!(h.bond_dims(), vec![6, 6, 8]);
    assert_represents(&h, &DIMS, |i| entry(&x, i) * entry(&y, i));
}

#[test]
fn test_scale_and_add_scalar_are_elementwise() {
    let x = x_train();
    let s = c(-0.8, 1.7);
    let scaled = x.scale(s);
    assert_eq!(scaled.bond_dims(), x.bond_dims());
    assert_represents(&scaled, &DIMS, |i| s * entry(&x, i));
    assert_represents(&x.add_scalar(s).expect("same dims"), &DIMS, |i| {
        entry(&x, i) + s
    });
}

#[test]
fn test_rounded_variants_represent_the_exact_result_without_truncation() {
    let (x, y) = (x_train(), y_train());
    let sum = x.add_rounded(&y, &no_truncation()).expect("same dims");
    assert_eq!(sum.canonical_form(), CanonicalForm::Mixed(0));
    assert_represents(&sum, &DIMS, |i| entry(&x, i) + entry(&y, i));

    let had = x.hadamard_rounded(&y, &no_truncation()).expect("same dims");
    assert_eq!(had.canonical_form(), CanonicalForm::Mixed(0));
    assert_represents(&had, &DIMS, |i| entry(&x, i) * entry(&y, i));
    // The interior unfoldings of a [3, 1, 2, 4] tensor have at most rank 3, 3 and 4.
    assert!(had.bond_dims().iter().zip([3, 3, 4]).all(|(&b, m)| b <= m));
}

#[test]
fn test_binary_operations_reject_different_physical_dimensions() {
    let x = x_train();
    // Same order and element count, two extents exchanged.
    let y = train(&[3, 2, 1, 4], &[2, 2, 2], 0.1);
    let t = no_truncation();
    for r in [
        x.add(&y),
        x.add_rounded(&y, &t),
        x.hadamard(&y),
        x.hadamard_rounded(&y, &t),
    ] {
        assert_eq!(r, Err(CausalTensorError::ShapeMismatch));
    }
    assert_eq!(x.inner(&y), Err(CausalTensorError::ShapeMismatch));
}

// ---- contraction of sites -------------------------------------------------------------------

#[test]
fn test_marginalize_every_proper_subset_of_sites() {
    let x = x_train();
    for mask in 0u32..15 {
        let summed: Vec<usize> = (0..4).filter(|k| mask >> k & 1 == 1).collect();
        let kept: Vec<usize> = (0..4).filter(|k| mask >> k & 1 == 0).collect();
        let kept_dims: Vec<usize> = kept.iter().map(|&k| DIMS[k]).collect();
        let m = x.marginalize(&summed).expect("a site is kept");
        assert_represents(&m, &kept_dims, |i| {
            indices(&DIMS)
                .iter()
                .filter(|full| kept.iter().zip(i).all(|(&k, &v)| full[k] == v))
                .map(|full| entry(&x, full))
                .fold(C::zero(), |a, b| a + b)
        });
    }
}

#[test]
fn test_marginalize_ignores_repeats_and_checks_the_site_bound() {
    let x = x_train();
    assert_eq!(x.marginalize(&[2, 2, 0]), x.marginalize(&[0, 2]));
    assert_eq!(
        x.marginalize(&[4]),
        Err(CausalTensorError::IndexOutOfBounds)
    );
    assert!(matches!(
        x.marginalize(&[3, 2, 1, 0]),
        Err(CausalTensorError::InvalidParameter(m)) if m.contains("every site")
    ));
}

#[test]
fn test_integrate_contracts_a_distinct_weight_on_every_site() {
    let x = x_train();
    let weights: Vec<CausalTensor<C>> = DIMS
        .iter()
        .enumerate()
        .map(|(k, &n)| {
            let w = (0..n)
                .map(|i| c(0.5 + (i * k) as f64, i as f64 - 0.3 * k as f64))
                .collect();
            CausalTensor::new(w, vec![n]).expect("weight")
        })
        .collect();
    // The weights enter without conjugation.
    let terms: Vec<C> = indices(&DIMS)
        .iter()
        .map(|idx| {
            idx.iter()
                .zip(&weights)
                .fold(entry(&x, idx), |a, (&i, w)| a * w.as_slice()[i])
        })
        .collect();
    let want = terms.iter().fold(C::zero(), |a, b| a + *b);
    let scale: f64 = terms.iter().map(|t| t.modulus()).sum();
    assert_near(
        x.integrate(&weights).expect("matching weights"),
        want,
        scale,
        "integrate",
    );

    assert_eq!(
        x.integrate(&weights[..3]),
        Err(CausalTensorError::DimensionMismatch)
    );
    let mut wrong = weights.clone();
    wrong.swap(2, 3);
    assert_eq!(x.integrate(&wrong), Err(CausalTensorError::ShapeMismatch));
}

// ---- canonical forms ------------------------------------------------------------------------

/// The `[rl·n, rr]` unfolding has orthonormal columns.
fn assert_left_isometry(g: &CausalTensor<C>) {
    let s = g.shape();
    let (rows, r) = (s[0] * s[1], s[2]);
    for a in 0..r {
        for b in 0..r {
            let dot = (0..rows)
                .map(|i| g.as_slice()[i * r + a].conjugate() * g.as_slice()[i * r + b])
                .fold(C::zero(), |p, q| p + q);
            let want = if a == b { C::one() } else { C::zero() };
            assert_near(dot, want, 1.0, "left isometry");
        }
    }
}

/// The `[rl, n·rr]` unfolding has orthonormal rows.
fn assert_right_isometry(g: &CausalTensor<C>) {
    let s = g.shape();
    let (r, cols) = (s[0], s[1] * s[2]);
    for a in 0..r {
        for b in 0..r {
            let dot = (0..cols)
                .map(|j| g.as_slice()[a * cols + j] * g.as_slice()[b * cols + j].conjugate())
                .fold(C::zero(), |p, q| p + q);
            let want = if a == b { C::one() } else { C::zero() };
            assert_near(dot, want, 1.0, "right isometry");
        }
    }
}

/// Cores left of `center` are left isometries, cores right of it right isometries, and the centre
/// core alone carries the norm of the tensor.
fn assert_centered(t: &CausalTensorTrain<C>, center: usize, norm: f64) {
    t.cores()[..center].iter().for_each(assert_left_isometry);
    t.cores()[center + 1..]
        .iter()
        .for_each(assert_right_isometry);
    let at_center = t.cores()[center]
        .as_slice()
        .iter()
        .map(|z| z.modulus_squared())
        .sum::<f64>()
        .sqrt();
    assert!((at_center - norm).abs() <= TOL * norm);
}

#[test]
fn test_canonical_forms_are_isometric_and_keep_the_tensor() {
    let x = x_train();
    let norm = x.norm().expect("norm").re();

    let l = x.left_canonicalize().expect("canonicalize");
    assert_eq!(l.canonical_form(), CanonicalForm::LeftAt(3));
    assert_centered(&l, 3, norm);
    assert_represents(&l, &DIMS, |i| entry(&x, i));

    let r = x.right_canonicalize().expect("canonicalize");
    assert_eq!(r.canonical_form(), CanonicalForm::RightAt(0));
    assert_centered(&r, 0, norm);
    assert_represents(&r, &DIMS, |i| entry(&x, i));

    for center in 0..4 {
        let m = x.canonicalize_at(center).expect("canonicalize");
        assert_eq!(m.canonical_form(), CanonicalForm::Mixed(center));
        assert_centered(&m, center, norm);
        assert_represents(&m, &DIMS, |i| entry(&x, i));
    }
    assert_eq!(
        x.canonicalize_at(4),
        Err(CausalTensorError::IndexOutOfBounds)
    );
}

#[test]
fn test_canonicalization_removes_bonds_above_the_unfolding_size() {
    // Bonds 7 and 9 exceed what a [2, 3, 2] tensor can use: 2 on both sides.
    let x = train(&[2, 3, 2], &[7, 9], 1.1);
    let l = x.left_canonicalize().expect("canonicalize");
    assert_eq!(l.bond_dims(), vec![2, 6]);
    let r = x.right_canonicalize().expect("canonicalize");
    assert_eq!(r.bond_dims(), vec![6, 2]);
    for t in [&l, &r] {
        assert_represents(t, &[2, 3, 2], |i| entry(&x, i));
    }
}

// ---- single-site trains ---------------------------------------------------------------------

#[test]
fn test_single_site_train_operations() {
    let dims = [5usize];
    let (x, y) = (train(&dims, &[], 0.2), train(&dims, &[], 1.9));
    assert_represents(&x.add(&y).expect("add"), &dims, |i| {
        entry(&x, i) + entry(&y, i)
    });
    assert_represents(&x.hadamard(&y).expect("hadamard"), &dims, |i| {
        entry(&x, i) * entry(&y, i)
    });
    assert_represents(
        &x.hadamard_rounded(&y, &no_truncation()).expect("hadamard"),
        &dims,
        |i| entry(&x, i) * entry(&y, i),
    );
    for (t, form) in [
        (x.left_canonicalize(), CanonicalForm::LeftAt(0)),
        (x.right_canonicalize(), CanonicalForm::RightAt(0)),
        (x.canonicalize_at(0), CanonicalForm::Mixed(0)),
        (x.round(&no_truncation()), CanonicalForm::Mixed(0)),
        (
            x.round(&no_truncation().randomized(2, 1)),
            CanonicalForm::Mixed(0),
        ),
    ] {
        let t = t.expect("single site");
        assert_eq!(t.canonical_form(), form);
        assert_represents(&t, &dims, |i| entry(&x, i));
    }
    assert!(matches!(
        x.marginalize(&[0]),
        Err(CausalTensorError::InvalidParameter(_))
    ));
}

// ---- order-0 algebraic identities -----------------------------------------------------------

#[test]
fn test_order_zero_identities_behave_as_the_scalars_zero_and_one() {
    let scalar = |t: &CausalTensorTrain<f64>| {
        let d = t.to_dense().expect("scalar");
        assert_eq!(d.shape(), &[] as &[usize]);
        assert_eq!(t.eval(&[]).expect("empty index"), d.as_slice()[0]);
        assert_eq!(t.integrate(&[]).expect("no weights"), d.as_slice()[0]);
        d.as_slice()[0]
    };
    for (value, t) in [
        (0.0, CausalTensorTrain::<f64>::zero()),
        (1.0, CausalTensorTrain::<f64>::one()),
    ] {
        assert_eq!(scalar(&t), value);
        assert_eq!(t.eval(&[0]), Err(CausalTensorError::DimensionMismatch));
        assert_eq!(t.norm().expect("norm"), value);
        assert_eq!(scalar(&t.left_canonicalize().expect("left")), value);
        assert_eq!(scalar(&t.right_canonicalize().expect("right")), value);
        assert_eq!(scalar(&t.round(&no_truncation()).expect("round")), value);
        assert_eq!(
            t.canonicalize_at(0),
            Err(CausalTensorError::IndexOutOfBounds)
        );
        for (other_value, other) in [
            (0.0, CausalTensorTrain::<f64>::zero()),
            (1.0, CausalTensorTrain::<f64>::one()),
        ] {
            let product = value * other_value;
            assert_eq!(t.inner(&other).expect("both order 0"), product);
            assert_eq!(scalar(&t.hadamard(&other).expect("order 0")), product);
            assert_eq!(
                scalar(
                    &t.hadamard_rounded(&other, &no_truncation())
                        .expect("order 0")
                ),
                product
            );
        }
    }
}

// ---- construction ---------------------------------------------------------------------------

#[test]
fn test_from_cores_error_variants() {
    let of = |shape: &[usize]| {
        CausalTensor::new(
            vec![C::one(); shape.iter().product::<usize>()],
            shape.to_vec(),
        )
        .expect("core")
    };
    let build = |shapes: &[&[usize]]| {
        CausalTensorTrain::<C>::from_cores(shapes.iter().map(|s| of(s)).collect())
    };
    assert!(build(&[&[1, 2, 3], &[3, 2, 1]]).is_ok());
    assert_eq!(build(&[]), Err(CausalTensorError::EmptyTensor));
    assert_eq!(build(&[&[1, 0, 1]]), Err(CausalTensorError::EmptyTensor));
    assert_eq!(
        build(&[&[1, 2, 1, 1]]),
        Err(CausalTensorError::DimensionMismatch)
    );
    for bad in [
        vec![&[2usize, 2, 1] as &[usize]],
        vec![&[1, 2, 2]],
        vec![&[2, 2, 3], &[3, 2, 1]],
        vec![&[1, 2, 3], &[3, 2, 2]],
        vec![&[1, 2, 3], &[2, 2, 1]],
    ] {
        assert_eq!(build(&bad), Err(CausalTensorError::BondDimensionMismatch));
    }
}

#[test]
fn test_dense_constructors_reject_empty_shapes() {
    let t = no_truncation();
    let scalar = CausalTensor::new(vec![C::one()], vec![]).expect("scalar");
    assert_eq!(
        CausalTensorTrain::from_dense(&scalar, &t),
        Err(CausalTensorError::EmptyTensor)
    );
    let empty = CausalTensor::<C>::new(vec![], vec![2, 0]).expect("empty");
    assert_eq!(
        CausalTensorTrain::from_dense(&empty, &t),
        Err(CausalTensorError::EmptyTensor)
    );
    for shape in [&[] as &[usize], &[3, 0]] {
        assert_eq!(
            CausalTensorTrain::<C>::from_fn(shape, |_| C::one(), &t),
            Err(CausalTensorError::EmptyTensor)
        );
    }
}

#[test]
fn test_from_fn_orders_indices_row_major() {
    let f = |i: &[usize]| c((i[0] * 100 + i[1] * 10 + i[2]) as f64, i[1] as f64);
    let t = CausalTensorTrain::from_fn(&[2, 3, 4], f, &no_truncation()).expect("small");
    assert_represents(&t, &[2, 3, 4], f);
}

/// 2²⁴ elements is the largest dense tensor the guard admits.
#[test]
#[cfg_attr(miri, ignore)] // Allocates 2^24 elements.
fn test_dense_guard_boundary() {
    let limit = 1usize << 24;
    let t = Truncation::<f32>::by_bond(1).expect("positive bond");
    let at = CausalTensorTrain::<f32>::from_fn(&[limit], |i| (i[0] % 7) as f32, &t)
        .expect("at the limit");
    assert_eq!(at.to_dense().expect("at the limit").as_slice()[9], 2.0);
    assert_eq!(
        CausalTensorTrain::<f32>::from_fn(&[limit + 1], |_| 1.0, &t),
        Err(CausalTensorError::RankExceeded)
    );
    assert_eq!(
        CausalTensorTrain::<f32>::ones(&[limit + 1]).to_dense(),
        Err(CausalTensorError::RankExceeded)
    );
}

/// Element counts beyond `usize` are refused like any other oversized tensor.
#[test]
fn test_dense_guard_holds_when_the_element_count_overflows() {
    let dims = [2usize; 64];
    assert_eq!(
        CausalTensorTrain::<f64>::ones(&dims).to_dense(),
        Err(CausalTensorError::RankExceeded)
    );
    let t = Truncation::<f64>::by_bond(1).expect("positive bond");
    assert_eq!(
        CausalTensorTrain::<f64>::from_fn(&dims, |_| 1.0, &t),
        Err(CausalTensorError::RankExceeded)
    );
}

// ---- equality -------------------------------------------------------------------------------

#[test]
fn test_equality_reads_cores_and_identity_kind_only() {
    let x = x_train();
    assert_eq!(x, train(&DIMS, &[2, 3, 2], 0.4));
    assert_ne!(x, train(&DIMS, &[2, 3, 2], 0.5));
    assert_ne!(
        CausalTensorTrain::<f64>::zero(),
        CausalTensorTrain::<f64>::one()
    );
    // A canonical train equals the same cores without the canonical tag.
    let l = x.left_canonicalize().expect("canonicalize");
    let untagged = CausalTensorTrain::from_cores(l.cores().to_vec()).expect("valid cores");
    assert_ne!(l.canonical_form(), untagged.canonical_form());
    assert_eq!(l, untagged);
}
