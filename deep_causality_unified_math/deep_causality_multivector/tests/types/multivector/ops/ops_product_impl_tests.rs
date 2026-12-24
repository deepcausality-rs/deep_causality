/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_multivector::{CausalMultiVector, Metric, MultiVector};
use deep_causality_num_complex::Complex;

#[test]
fn test_outer_product() {
    let m = Metric::Euclidean(2);
    let e1 = CausalMultiVector::new(vec![0.0, 1.0, 0.0, 0.0], m).unwrap();
    let e2 = CausalMultiVector::new(vec![0.0, 0.0, 1.0, 0.0], m).unwrap();

    // e1 ^ e2 = e12
    let res = e1.outer_product(&e2);
    assert_eq!(res.data()[3], 1.0);

    // e1 ^ e1 = 0
    let res2 = e1.outer_product(&e1);
    assert!(res2.data().iter().all(|&x| x == 0.0));
}

#[test]
fn test_inner_product() {
    let m = Metric::Euclidean(2);
    let e1 = CausalMultiVector::new(vec![0.0, 1.0, 0.0, 0.0], m).unwrap();
    let e2 = CausalMultiVector::new(vec![0.0, 0.0, 1.0, 0.0], m).unwrap();

    // e1 . e2 = 0
    let res = e1.inner_product(&e2);
    assert!(res.data().iter().all(|&x| x == 0.0));

    // e1 . e1 = 1
    let res2 = e1.inner_product(&e1);
    assert_eq!(res2.data()[0], 1.0);
}

#[test]
fn test_geometric_product_euclidean() {
    // Euclidean 2D: e1*e1 = 1, e2*e2 = 1, e1*e2 = e12, e2*e1 = -e12
    let m = Metric::Euclidean(2);

    // e1 (index 1) * e2 (index 2) -> e12 (index 3)
    let e1 = CausalMultiVector::new(vec![0.0, 1.0, 0.0, 0.0], m).unwrap();
    let e2 = CausalMultiVector::new(vec![0.0, 0.0, 1.0, 0.0], m).unwrap();

    let e1e2 = e1.clone() * e2.clone();
    assert_eq!(e1e2.data()[3], 1.0); // e12 component

    // e2 * e1 -> -e12
    let e2e1 = e2 * e1.clone();
    assert_eq!(e2e1.data()[3], -1.0);

    // e1 * e1 -> 1
    let e1sq = e1.clone() * e1;
    assert_eq!(e1sq.data()[0], 1.0);
}

#[test]
fn test_geometric_product_minkowski() {
    // Minkowski 2D: e0^2 = 1, e1^2 = -1
    // e0 is index 1, e1 is index 2
    let m = Metric::Minkowski(2);

    let e0 = CausalMultiVector::new(vec![0.0, 1.0, 0.0, 0.0], m).unwrap();
    let e1 = CausalMultiVector::new(vec![0.0, 0.0, 1.0, 0.0], m).unwrap();

    // e0 * e0 = 1
    let e0sq = e0.clone() * e0.clone();
    assert_eq!(e0sq.data()[0], 1.0);

    // e1 * e1 = -1
    let e1sq = e1.clone() * e1;
    assert_eq!(e1sq.data()[0], -1.0);
}

#[test]
fn test_geometric_product_pga() {
    // PGA 2D: e0^2 = 0, e1^2 = 1
    let m = Metric::PGA(2);

    let e0 = CausalMultiVector::new(vec![0.0, 1.0, 0.0, 0.0], m).unwrap();
    let e1 = CausalMultiVector::new(vec![0.0, 0.0, 1.0, 0.0], m).unwrap();

    // e0 * e0 = 0
    let e0sq = e0.clone() * e0;
    assert_eq!(e0sq.data()[0], 0.0);

    // e1 * e1 = 1
    let e1sq = e1.clone() * e1;
    assert_eq!(e1sq.data()[0], 1.0);
}

#[test]
fn test_geometric_product_sparse_high_dim() {
    // Use a dimension > SPARSE_THRESHOLD (e.g., 7)
    let dim = 7;
    let size = 1 << dim; // 128 elements
    let m = Metric::Euclidean(dim);

    // Create sparse vectors: A = e1, B = e2
    let mut data_a = vec![0.0; size];
    data_a[1] = 1.0; // e1
    let a = CausalMultiVector::new(data_a, m).unwrap();

    let mut data_b = vec![0.0; size];
    data_b[2] = 1.0; // e2
    let b = CausalMultiVector::new(data_b, m).unwrap();

    // e1 * e2 = e12 (index 3)
    let product = a * b;

    // The result should be sparse, with only e12 (index 3) having a coefficient of 1.0
    assert_eq!(product.data()[3], 1.0);
    // All other coefficients should be zero
    for (idx, &val) in product.data().iter().enumerate() {
        if idx != 3 {
            assert_eq!(val, 0.0);
        }
    }
}

#[test]
fn test_commutator_lie_euclidean() {
    let m = Metric::Euclidean(2);
    let e1 = CausalMultiVector::new(vec![0.0, 1.0, 0.0, 0.0], m).unwrap();
    let e2 = CausalMultiVector::new(vec![0.0, 0.0, 1.0, 0.0], m).unwrap();
    let e12 = CausalMultiVector::new(vec![0.0, 0.0, 0.0, 1.0], m).unwrap();

    // [e1, e2] = e1*e2 - e2*e1 = e12 - (-e12) = 2*e12
    let res = e1.commutator_lie(&e2);
    assert_eq!(res.data()[3], 2.0);
    assert_eq!(res.data()[0], 0.0);
    assert_eq!(res.data()[1], 0.0);
    assert_eq!(res.data()[2], 0.0);

    // [e1, e1] = 0
    let res_self = e1.commutator_lie(&e1);
    assert!(res_self.data().iter().all(|&x| x == 0.0));

    // [e12, e1] = e12*e1 - e1*e12 = (-e2) - (e2) = -2e2
    // e12*e1 = (e1^e2)*e1 = (e1e2)e1 = e1(e2e1) = e1(-e1e2) = -(e1e1)e2 = -e2
    // e1*e12 = e1(e1e2) = (e1e1)e2 = e2
    let res_e12_e1 = e12.commutator_lie(&e1);
    assert_eq!(res_e12_e1.data()[2], -2.0);
}

#[test]
fn test_commutator_lie_minkowski() {
    // Minkowski 2D: e0^2 = 1, e1^2 = -1
    let m = Metric::Minkowski(2);
    let e0 = CausalMultiVector::new(vec![0.0, 1.0, 0.0, 0.0], m).unwrap(); // e0 corresponds to index 1
    let e1_b = CausalMultiVector::new(vec![0.0, 0.0, 1.0, 0.0], m).unwrap(); // e1 corresponds to index 2
    let e01 = CausalMultiVector::new(vec![0.0, 0.0, 0.0, 1.0], m).unwrap(); // e01 corresponds to index 3

    // [e0, e1] = e0*e1 - e1*e0 = e01 - (-e01) = 2*e01
    let res = e0.commutator_lie(&e1_b);
    assert_eq!(res.data()[3], 2.0);
    assert!(
        res.data()
            .iter()
            .enumerate()
            .all(|(idx, &x)| if idx != 3 { x == 0.0 } else { true })
    );

    // [e0, e0] = 0
    let res_self = e0.commutator_lie(&e0);
    assert!(res_self.data().iter().all(|&x| x == 0.0));

    // [e01, e0] = e01*e0 - e0*e01 = (-e1) - (e1) = -2e1
    // e01*e0 = (e0^e1)*e0 = (e0e1)e0 = e0(-e0e1) = -(e0e0)e1 = -e1
    // e0*e01 = e0(e0e1) = (e0e0)e1 = e1
    let res_e01_e0 = e01.commutator_lie(&e0);
    assert_eq!(res_e01_e0.data()[2], -2.0); // e1 is at index 2
}

#[test]
fn test_commutator_geometric_euclidean() {
    let m = Metric::Euclidean(2);
    let e1 = CausalMultiVector::new(vec![0.0, 1.0, 0.0, 0.0], m).unwrap();
    let e2 = CausalMultiVector::new(vec![0.0, 0.0, 1.0, 0.0], m).unwrap();

    // e1 x e2 = 0.5 * (e1*e2 - e2*e1) = 0.5 * (e12 - (-e12)) = 0.5 * (2*e12) = e12
    let res = e1.commutator_geometric(&e2);
    assert_eq!(res.data()[3], 1.0);
    assert_eq!(res.data()[0], 0.0);
    assert_eq!(res.data()[1], 0.0);
    assert_eq!(res.data()[2], 0.0);

    // e1 x e1 = 0
    let res_self = e1.commutator_geometric(&e1);
    assert!(res_self.data().iter().all(|&x| x == 0.0));
}

#[test]
fn test_commutator_geometric_minkowski() {
    let m = Metric::Minkowski(2);
    let e0 = CausalMultiVector::new(vec![0.0, 1.0, 0.0, 0.0], m).unwrap();
    let e1_b = CausalMultiVector::new(vec![0.0, 0.0, 1.0, 0.0], m).unwrap();

    // e0 x e1 = 0.5 * (e0*e1 - e1*e0) = 0.5 * (e01 - (-e01)) = 0.5 * (2*e01) = e01
    let res = e0.commutator_geometric(&e1_b);
    assert_eq!(res.data()[3], 1.0);
    assert!(
        res.data()
            .iter()
            .enumerate()
            .all(|(idx, &x)| if idx != 3 { x == 0.0 } else { true })
    );

    // e0 x e0 = 0
    let res_self = e0.commutator_geometric(&e0);
    assert!(res_self.data().iter().all(|&x| x == 0.0));
}

// `unchecked` skips the `2^dim` length check. A coefficient vector shorter than `2^dim` panics
// in every product rather than contributing a truncated result.
fn short_operands() -> (CausalMultiVector<f64>, CausalMultiVector<f64>) {
    let m = Metric::Euclidean(2);
    let full = CausalMultiVector::new(vec![1.0; 4], m).unwrap();
    let short = CausalMultiVector::unchecked(vec![1.0; 3], m);
    (full, short)
}

#[test]
#[should_panic(expected = "out of range")]
fn test_geometric_product_short_rhs_panics() {
    let (full, short) = short_operands();
    full.geometric_product(&short);
}

#[test]
#[should_panic(expected = "out of range")]
fn test_outer_product_short_rhs_panics() {
    let (full, short) = short_operands();
    full.outer_product(&short);
}

#[test]
#[should_panic(expected = "out of range")]
fn test_outer_product_short_lhs_panics() {
    let (full, short) = short_operands();
    short.outer_product(&full);
}

#[test]
#[should_panic(expected = "out of range")]
fn test_inner_product_short_rhs_panics() {
    let (full, short) = short_operands();
    full.inner_product(&short);
}

#[test]
#[should_panic(expected = "out of range")]
fn test_commutator_lie_short_rhs_panics() {
    let (full, short) = short_operands();
    full.commutator_lie(&short);
}

// ============================================================================
// Algebra laws on dense multi-grade operands
//
// Every coefficient is a small non-zero integer, so all sums and products are exact in f64 and
// the laws hold with equality.
// ============================================================================

type Mv = CausalMultiVector<f64>;

/// A multivector with a non-zero integer coefficient of magnitude at most 4 on every blade.
fn dense_mv(metric: Metric, seed: u64) -> Mv {
    let mut state = seed;
    let data = (0..1_usize << metric.dimension())
        .map(|_| {
            // Knuth's MMIX linear congruential generator.
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let magnitude = ((state >> 33) % 4 + 1) as f64;
            if (state >> 40) & 1 == 0 {
                magnitude
            } else {
                -magnitude
            }
        })
        .collect();
    CausalMultiVector::new(data, metric).unwrap()
}

fn blade(metric: Metric, index: usize) -> Mv {
    let mut data = vec![0.0; 1 << metric.dimension()];
    data[index] = 1.0;
    CausalMultiVector::new(data, metric).unwrap()
}

/// Positive, negative, null and mixed signatures from dimension 0 up to dimension 7, where the
/// product switches from the dense to the sparse loop.
fn signatures() -> [Metric; 12] {
    [
        Metric::Euclidean(0),
        Metric::Euclidean(1),
        Metric::NonEuclidean(1),
        Metric::PGA(1),
        Metric::Euclidean(3),
        Metric::NonEuclidean(3),
        Metric::Minkowski(4),
        Metric::Lorentzian(4),
        Metric::PGA(4),
        Metric::Generic { p: 2, q: 2, r: 1 },
        Metric::Custom {
            dim: 6,
            neg_mask: 0b010110,
            zero_mask: 0b100000,
        },
        Metric::Custom {
            dim: 7,
            neg_mask: 0b0101100,
            zero_mask: 0b1000001,
        },
    ]
}

/// The product computed from the defining relations: each pair of blades is one word of
/// generators, sorted by adjacent swaps (`e_i e_j = -e_j e_i`) and contracted by the metric.
fn product_by_rewriting(a: &Mv, b: &Mv) -> Vec<f64> {
    let metric = a.metric();
    let dim = metric.dimension();
    let mut out = vec![0.0; 1 << dim];
    for (i, x) in a.data().iter().enumerate() {
        for (j, y) in b.data().iter().enumerate() {
            let bits = |m: usize| (0..dim).filter(move |g| m & (1 << g) != 0);
            let mut word: Vec<usize> = bits(i).chain(bits(j)).collect();
            let mut sign = 1;
            let mut k = 0;
            while k + 1 < word.len() {
                if word[k] == word[k + 1] {
                    sign *= metric.sign_of_sq(word[k]);
                    word.drain(k..k + 2);
                    k = 0;
                } else if word[k] > word[k + 1] {
                    word.swap(k, k + 1);
                    sign = -sign;
                    k = 0;
                } else {
                    k += 1;
                }
            }
            let index: usize = word.iter().map(|g| 1 << g).sum();
            out[index] += f64::from(sign) * x * y;
        }
    }
    out
}

/// `sum over r, s of <A_r B_s>_k`, with `k = target(r, s)`; pairs without a target are skipped.
fn graded_part(a: &Mv, b: &Mv, target: impl Fn(u32, u32) -> Option<u32>) -> Mv {
    let n = a.metric().dimension() as u32;
    let mut sum = Mv::zero(a.metric());
    for r in 0..=n {
        for s in 0..=n {
            if let Some(k) = target(r, s) {
                let product = a
                    .grade_projection(r)
                    .geometric_product(&b.grade_projection(s));
                sum += product.grade_projection(k);
            }
        }
    }
    sum
}

/// The grade involution: every generator changes sign, so grade `k` is scaled by `(-1)^k`.
fn involute(a: &Mv) -> Mv {
    let n = a.metric().dimension() as u32;
    (0..=n).fold(Mv::zero(a.metric()), |sum, k| {
        let part = a.grade_projection(k);
        if k % 2 == 0 {
            &sum + &part
        } else {
            &sum - &part
        }
    })
}

#[test]
fn test_products_follow_the_generator_relations_in_every_signature() {
    for m in signatures() {
        let (a, b) = (dense_mv(m, 1), dense_mv(m, 2));
        let expected = product_by_rewriting(&a, &b);
        assert_eq!(a.geometric_product(&b).data(), &expected, "{m:?}");
        assert_eq!(a.geometric_product_general(&b).data(), &expected, "{m:?}");
        assert_eq!((&a * &b).data(), &expected, "{m:?}");
        assert_eq!((a * b).data(), &expected, "{m:?}");
    }
}

#[test]
fn test_geometric_product_is_associative_and_distributive() {
    for m in signatures() {
        let (a, b, c) = (dense_mv(m, 3), dense_mv(m, 4), dense_mv(m, 5));
        let (ab, bc) = (a.geometric_product(&b), b.geometric_product(&c));
        assert_eq!(ab.geometric_product(&c), a.geometric_product(&bc), "{m:?}");

        let ac = a.geometric_product(&c);
        assert_eq!(a.geometric_product(&(&b + &c)), &ab + &ac, "{m:?}");
        assert_eq!((&a + &b).geometric_product(&c), &ac + &bc, "{m:?}");
    }
}

#[test]
fn test_reversion_reverses_products_and_grade_involution_preserves_them() {
    for m in signatures() {
        let (a, b) = (dense_mv(m, 6), dense_mv(m, 7));
        let ab = a.geometric_product(&b);
        assert_eq!(
            ab.reversion(),
            b.reversion().geometric_product(&a.reversion()),
            "{m:?}"
        );
        assert_eq!(
            involute(&ab),
            involute(&a).geometric_product(&involute(&b)),
            "{m:?}"
        );
    }
}

/// The square of the pseudoscalar is `(-1)^(n(n-1)/2 + q)`, on both sides of the dense limit.
#[test]
fn test_pseudoscalar_square_up_to_dimension_sixteen() {
    for n in 1..=16_usize {
        for (metric, q) in [
            (Metric::Euclidean(n), 0),
            (Metric::NonEuclidean(n), n),
            (Metric::Minkowski(n), n - 1),
            (Metric::Lorentzian(n), 1),
        ] {
            let i = Mv::pseudoscalar(metric);
            let expected = if (n * (n - 1) / 2 + q).is_multiple_of(2) {
                1.0
            } else {
                -1.0
            };
            let square = i.geometric_product(&i);
            assert_eq!(square, Mv::scalar(expected, metric), "{metric:?}");
        }
        let null = Mv::pseudoscalar(Metric::PGA(n));
        assert_eq!(null.geometric_product(&null), Mv::zero(Metric::PGA(n)));
    }
}

/// A zero operand annihilates the product on either side, in both loops.
#[test]
fn test_zero_annihilates_products() {
    for m in [Metric::Minkowski(4), Metric::Minkowski(7)] {
        let (a, zero) = (dense_mv(m, 8), Mv::zero(m));
        for product in [
            a.geometric_product(&zero),
            zero.geometric_product(&a),
            a.outer_product(&zero),
            zero.outer_product(&a),
            a.inner_product(&zero),
            zero.inner_product(&a),
            a.commutator_lie(&zero),
            zero.commutator_lie(&a),
        ] {
            assert_eq!(product, zero, "{m:?}");
        }
    }
}

#[test]
fn test_outer_product_is_the_top_grade_part() {
    for m in signatures() {
        let n = m.dimension() as u32;
        let (a, b, c) = (dense_mv(m, 9), dense_mv(m, 10), dense_mv(m, 11));
        let ab = a.outer_product(&b);
        let top = graded_part(&a, &b, |r, s| (r + s <= n).then_some(r + s));
        assert_eq!(ab, top, "{m:?}");
        assert_eq!(
            ab.outer_product(&c),
            a.outer_product(&b.outer_product(&c)),
            "{m:?}"
        );
    }
}

/// The wedge product uses no metric: the coefficients agree across signatures.
#[test]
fn test_outer_product_does_not_depend_on_the_metric() {
    let euclidean = Metric::Euclidean(4);
    let expected = dense_mv(euclidean, 12).outer_product(&dense_mv(euclidean, 13));
    for m in [
        Metric::NonEuclidean(4),
        Metric::Minkowski(4),
        Metric::PGA(4),
    ] {
        let wedge = dense_mv(m, 12).outer_product(&dense_mv(m, 13));
        assert_eq!(wedge.data(), expected.data(), "{m:?}");
    }
}

/// The left contraction is `<A_r B_s>_{s-r}`, is adjoint to the wedge product, and together with
/// the wedge product splits the product with a vector.
#[test]
fn test_inner_product_contraction_identities() {
    for m in signatures() {
        let (a, b, c) = (dense_mv(m, 14), dense_mv(m, 15), dense_mv(m, 16));
        assert_eq!(
            a.inner_product(&b),
            graded_part(&a, &b, |r, s| s.checked_sub(r)),
            "{m:?}"
        );
        // (A ^ B) _| C = A _| (B _| C)
        assert_eq!(
            a.outer_product(&b).inner_product(&c),
            a.inner_product(&b.inner_product(&c)),
            "{m:?}"
        );
        // v B = v _| B + v ^ B
        let v = a.grade_projection(1);
        assert_eq!(
            v.geometric_product(&b),
            &v.inner_product(&b) + &v.outer_product(&b),
            "{m:?}"
        );
    }
}

#[test]
fn test_commutators_are_the_antisymmetric_part_and_satisfy_jacobi() {
    for m in signatures() {
        let (a, b, c) = (dense_mv(m, 17), dense_mv(m, 18), dense_mv(m, 19));
        let lie = a.commutator_lie(&b);
        assert_eq!(
            lie,
            &a.geometric_product(&b) - &b.geometric_product(&a),
            "{m:?}"
        );
        assert_eq!(a.commutator(&b), lie, "{m:?}");
        assert_eq!(&a.commutator_geometric(&b) * 2.0, lie, "{m:?}");

        let cyclic = |x: &Mv, y: &Mv, z: &Mv| x.commutator_lie(&y.commutator_lie(z));
        let jacobi = &(&cyclic(&a, &b, &c) + &cyclic(&b, &c, &a)) + &cyclic(&c, &a, &b);
        assert_eq!(jacobi, Mv::zero(m), "{m:?}");
    }
}

/// Blades of a 20-dimensional algebra whose masks span the whole index range.
#[test]
fn test_products_of_high_blades() {
    let m = Metric::Minkowski(20);
    let (low, high) = (1_usize, 1_usize << 19);
    let i = Mv::pseudoscalar(m);

    // e19 e0 = -e0 e19
    let product = blade(m, high).geometric_product(&blade(m, low));
    assert_eq!(product.get(high | low), Some(&-1.0));
    assert_eq!(product.data().iter().filter(|x| **x != 0.0).count(), 1);

    // I e19 = e19² (e0 .. e18) = -(e0 .. e18)
    let product = i.geometric_product(&blade(m, high));
    assert_eq!(product.get(high - 1), Some(&-1.0));

    // I e0 = (-1)^19 e0² (e1 .. e19) = -(e1 .. e19)
    let product = i.geometric_product(&blade(m, low));
    assert_eq!(product.get((1 << 20) - 2), Some(&-1.0));
}

/// A product that overflows is infinite in the overflowing component and nowhere NaN, in the dense
/// loop as in the sparse one.
#[test]
fn test_complex_product_overflow_is_infinite_in_both_loops() {
    for m in [Metric::Euclidean(2), Metric::Euclidean(7)] {
        let zero = Complex::new(0.0, 0.0);
        let with = |index: usize| {
            let mut data = vec![zero; 1 << m.dimension()];
            data[index] = Complex::new(1e200, 0.0);
            CausalMultiVector::new(data, m).unwrap()
        };
        let forward = with(1).geometric_product(&with(2));
        assert_eq!(forward.data()[3], Complex::new(f64::INFINITY, 0.0), "{m:?}");
        let backward = with(2).geometric_product(&with(1));
        assert_eq!(backward.data()[3].re, f64::NEG_INFINITY, "{m:?}");
        assert_eq!(backward.data()[3].im, 0.0, "{m:?}");
    }
}

// The operands below have the same dimension and data length and differ in signature only.
fn mismatched_signatures() -> (Mv, Mv) {
    (
        dense_mv(Metric::Euclidean(2), 20),
        dense_mv(Metric::Minkowski(2), 21),
    )
}

#[test]
#[should_panic(expected = "Geometric Product Metric mismatch: Euclidean(2) vs Minkowski(2)")]
fn test_geometric_product_signature_mismatch_panics() {
    let (a, b) = mismatched_signatures();
    MultiVector::geometric_product(&a, &b);
}

#[test]
#[should_panic(expected = "Metric mismatch")]
fn test_outer_product_signature_mismatch_panics() {
    let (a, b) = mismatched_signatures();
    a.outer_product(&b);
}

#[test]
#[should_panic(expected = "Metric mismatch")]
fn test_inner_product_signature_mismatch_panics() {
    let (a, b) = mismatched_signatures();
    a.inner_product(&b);
}

#[test]
#[should_panic(expected = "Metric mismatch")]
fn test_commutator_lie_signature_mismatch_panics() {
    let (a, b) = mismatched_signatures();
    a.commutator_lie(&b);
}
