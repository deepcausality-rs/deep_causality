/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The `CsrMatrixWitness` higher-kinded surface: `Functor`, `Foldable`, `Pure`, `Applicative` and
//! `CoMonad` over the stored entries.
//!
//! `Monad` and `Adjunction` are absent; the reason is stated at the end of
//! `src/extensions/hkt/csr_matrix_witness.rs`.

use deep_causality_haft::{Functor, HKT};
use deep_causality_linear::{CsrMatrix, CsrMatrixWitness};

#[test]
fn test_the_witness_projects_to_the_sparse_matrix_it_stands_for() {
    // The projection itself is settled by the build: if `Type<f64>` were not `CsrMatrix<f64>`
    // the annotation below would not compile, so asserting on `shape()` and `values()` of a
    // value built by `from_triplets` reports nothing the compiler had not already refused.
    // What is worth running is a *use* of the projection through a trait method.
    let matrix: <CsrMatrixWitness as HKT>::Type<f64> =
        CsrMatrix::from_triplets(1, 3, &[(0, 0, 1.0), (0, 1, 2.0), (0, 2, 3.0)]).unwrap();

    let mapped = <CsrMatrixWitness as Functor<CsrMatrixWitness>>::fmap(matrix.clone(), |x| x);
    assert_eq!(
        mapped, matrix,
        "the witness maps the container it projects to"
    );
}

// ---- the traits the witness carries -------------------------------------------------------------

#[cfg(test)]
mod stored_entries {
    use deep_causality_haft::{Applicative, CoMonad, Foldable, Functor, Pure};
    use deep_causality_linear::{CsrMatrix, CsrMatrixWitness};

    fn m() -> CsrMatrix<f64> {
        CsrMatrix::from_triplets(2, 2, &[(0, 0, 1.0), (0, 1, 2.0), (1, 1, 3.0)]).unwrap()
    }

    #[test]
    fn test_fmap_maps_the_stored_entries_and_keeps_the_shape() {
        let doubled = <CsrMatrixWitness as Functor<CsrMatrixWitness>>::fmap(m(), |x| x * 2.0);
        assert_eq!(doubled.shape(), (2, 2));
        assert_eq!(doubled.values(), &vec![2.0, 4.0, 6.0]);
    }

    #[test]
    fn test_fmap_leaves_the_structural_zeros_alone() {
        // Three stored entries in a 2x2, so one position is structurally zero and is not visited.
        let mapped = <CsrMatrixWitness as Functor<CsrMatrixWitness>>::fmap(m(), |x| x + 100.0);
        assert_eq!(
            mapped.values().len(),
            3,
            "the structural zero did not become 100"
        );
    }

    #[test]
    fn test_functor_identity() {
        let mapped = <CsrMatrixWitness as Functor<CsrMatrixWitness>>::fmap(m(), |x| x);
        assert_eq!(mapped, m());
    }

    #[test]
    fn test_functor_composition() {
        let f = |x: f64| x + 1.0;
        let g = |x: f64| x * 2.0;
        let composed = <CsrMatrixWitness as Functor<CsrMatrixWitness>>::fmap(m(), move |x| g(f(x)));
        let sequential = <CsrMatrixWitness as Functor<CsrMatrixWitness>>::fmap(
            <CsrMatrixWitness as Functor<CsrMatrixWitness>>::fmap(m(), f),
            g,
        );
        assert_eq!(composed, sequential);
    }

    #[test]
    fn test_fold_visits_the_stored_entries_in_order() {
        // A sum cannot see the decision this fold documents. The fixture is a 2x2 storing
        // [1.0, 2.0, 3.0] with one structural zero, and a fold over the dense logical matrix
        // [1.0, 2.0, 0.0, 3.0] also totals 6.0. Record what was visited instead.
        let seen = <CsrMatrixWitness as Foldable<CsrMatrixWitness>>::fold(
            m(),
            Vec::new(),
            |mut acc, x| {
                acc.push(x);
                acc
            },
        );
        assert_eq!(
            seen,
            vec![1.0, 2.0, 3.0],
            "folds the three stored entries row-major, never the structural zero"
        );
    }

    #[test]
    fn test_fold_respects_the_initial_value() {
        let sum =
            <CsrMatrixWitness as Foldable<CsrMatrixWitness>>::fold(m(), 10.0, |acc, x| acc + x);
        assert_eq!(sum, 16.0);
    }

    #[test]
    fn test_pure_builds_the_one_by_one() {
        let p: CsrMatrix<f64> = CsrMatrixWitness::pure(42.0);
        assert_eq!(p.shape(), (1, 1));
        assert_eq!(p.get_value_at(0, 0), 42.0);
    }

    #[test]
    fn test_apply_applies_pointwise() {
        // `fmap` reaches the multi-entry path that `pure` alone cannot build, so the pointwise
        // behaviour is exercised on a matrix with more than one stored entry.
        let fns: CsrMatrix<fn(f64) -> f64> =
            <CsrMatrixWitness as Functor<CsrMatrixWitness>>::fmap(m(), |_| {
                (|x| x * 10.0) as fn(f64) -> f64
            });
        let applied = <CsrMatrixWitness as Applicative<CsrMatrixWitness>>::apply(fns, m());
        assert_eq!(applied.values(), &vec![10.0, 20.0, 30.0]);
        assert_eq!(applied.shape(), (2, 2));
    }

    #[test]
    fn test_apply_satisfies_the_applicative_identity_law() {
        // apply(pure(id), v) == v, with the CSR invariant checked alongside: the last row
        // pointer must equal the number of stored values.
        let idf: CsrMatrix<fn(f64) -> f64> = CsrMatrixWitness::pure((|x| x) as fn(f64) -> f64);
        let out = <CsrMatrixWitness as Applicative<CsrMatrixWitness>>::apply(idf, m());
        assert_eq!(out, m(), "applicative identity");
        assert_eq!(
            out.row_indices().last().copied(),
            Some(out.values().len()),
            "CSR row pointer must agree with values"
        );
    }

    #[test]
    fn test_extract_reads_the_first_stored_entry() {
        assert_eq!(
            <CsrMatrixWitness as CoMonad<CsrMatrixWitness>>::extract(&m()),
            1.0
        );
    }

    #[test]
    #[should_panic(expected = "stores nothing")]
    fn test_extract_panics_on_a_matrix_that_stores_nothing() {
        let empty: CsrMatrix<f64> = CsrMatrix::new();
        let _ = <CsrMatrixWitness as CoMonad<CsrMatrixWitness>>::extract(&empty);
    }

    #[test]
    fn test_extend_extract_is_the_identity() {
        // The comonad law. It holds because `extend` rotates each stored position to the front
        // before applying `f`, rather than handing `f` the whole container every time.
        let extended = <CsrMatrixWitness as CoMonad<CsrMatrixWitness>>::extend(
            &m(),
            <CsrMatrixWitness as CoMonad<CsrMatrixWitness>>::extract,
        );
        assert_eq!(extended, m());
    }
}

// ---- the applicative and comonad laws over the stored entries -----------------------------------

#[cfg(test)]
mod laws {
    use deep_causality_haft::{Applicative, CoMonad, Foldable, Functor, Pure};
    use deep_causality_linear::{CsrMatrix, CsrMatrixWitness as W};

    type Fun = fn(i64) -> i64;

    /// Pairwise non-commuting, so an exchanged pairing changes the answer.
    const FUNS: [Fun; 3] = [|x| x + 7, |x| 3 * x, |x| x * x - 1];

    /// Matrices storing 0, 1, 1, 2 and 3 entries. The two single-entry ones differ in shape: only
    /// the `1x1` is what `pure` builds.
    fn values() -> Vec<CsrMatrix<i64>> {
        vec![
            CsrMatrix::zero(2, 3),
            W::pure(5),
            CsrMatrix::from_triplets(3, 2, &[(2, 1, 4)]).expect("in range"),
            CsrMatrix::from_triplets(2, 2, &[(0, 1, 2), (1, 0, -3)]).expect("in range"),
            CsrMatrix::from_triplets(3, 4, &[(0, 3, 1), (2, 0, 2), (2, 2, 6)]).expect("in range"),
        ]
    }

    /// The same patterns holding functions, starting `shift` places into [`FUNS`].
    fn functions(shift: usize) -> Vec<CsrMatrix<Fun>> {
        values()
            .into_iter()
            .map(|m| {
                let mut k = shift;
                W::fmap(m, |_| {
                    k += 1;
                    FUNS[k % 3]
                })
            })
            .collect()
    }

    fn assert_well_formed<T>(m: &CsrMatrix<T>) {
        let (rows, cols) = m.shape();
        assert_eq!(m.row_indices().len(), rows + 1);
        assert_eq!(m.row_indices()[0], 0);
        assert!(m.row_indices().windows(2).all(|w| w[0] <= w[1]));
        assert_eq!(m.row_indices()[rows], m.values().len());
        assert_eq!(m.col_indices().len(), m.values().len());
        assert!(m.col_indices().iter().all(|&c| c < cols));
    }

    #[test]
    fn test_functor_composition_with_functions_that_do_not_commute() {
        for m in values() {
            let two_steps = W::fmap(W::fmap(m.clone(), FUNS[0]), FUNS[1]);
            assert_eq!(two_steps, W::fmap(m, |x| FUNS[1](FUNS[0](x))));
        }
    }

    #[test]
    fn test_applicative_identity_at_every_stored_count() {
        for m in values() {
            assert_eq!(W::apply(W::pure(|x: i64| x), m.clone()), m);
        }
    }

    #[test]
    fn test_applicative_homomorphism() {
        for f in FUNS {
            assert_eq!(W::apply(W::pure(f), W::pure(4)), W::pure(f(4)));
        }
    }

    /// `apply(u, pure(y)) == apply(pure(|f| f(y)), u)`: both sides have the structure of `u`,
    /// whatever its shape and however few functions it stores.
    #[test]
    fn test_applicative_interchange_keeps_the_structure_of_the_functions() {
        for u in functions(0) {
            let left = W::apply(u.clone(), W::pure(4));
            let right = W::apply(W::pure(|f: Fun| f(4)), u.clone());
            assert_eq!(left, right);
            assert_eq!(left.shape(), u.shape());
            assert_eq!(left.col_indices(), u.col_indices());
        }
    }

    /// `apply(apply(fmap(u, compose), v), w) == apply(u, apply(v, w))` over every combination of
    /// stored counts.
    #[test]
    fn test_applicative_composition_over_every_combination_of_stored_counts() {
        for u in functions(0) {
            for v in functions(1) {
                for w in values() {
                    let composed = W::fmap(u.clone(), |f: Fun| move |g: Fun| move |x: i64| f(g(x)));
                    let left = W::apply(W::apply(composed, v.clone()), w.clone());
                    let right = W::apply(u.clone(), W::apply(v.clone(), w.clone()));
                    assert_eq!(left, right);
                    assert_well_formed(&left);
                }
            }
        }
    }

    #[test]
    fn test_apply_pairs_in_storage_order_and_stops_at_the_shorter_side() {
        let two: CsrMatrix<Fun> = functions(2).swap_remove(3);
        let three = values().swap_remove(4);
        // The functions are x + 7 and 3x; the values are 1, 2 and 6.
        let out = W::apply(two, three.clone());
        assert_eq!(out.values(), &vec![8, 6]);
        assert_eq!(out.shape(), three.shape());
        assert_eq!(out.col_indices(), &vec![3, 0]);
        assert_eq!(out.row_indices(), &vec![0, 1, 1, 2]);
    }

    /// Folds the view with a positional weight, so the result depends on the rotation.
    fn weighted(m: &CsrMatrix<i64>) -> i64 {
        W::fold(m.clone(), 0, |acc, x| 10 * acc + x)
    }

    #[test]
    fn test_extend_hands_each_stored_position_its_own_rotation() {
        let m = values().swap_remove(4);
        let out = W::extend(&m, weighted);
        // The stored entries are 1, 2, 6, read from each in turn.
        assert_eq!(out.values(), &vec![126, 261, 612]);
        assert_eq!(out.col_indices(), m.col_indices());
        assert_eq!(out.row_indices(), m.row_indices());
        assert_eq!(out.shape(), m.shape());
    }

    #[test]
    fn test_the_comonad_laws() {
        let g = |m: &CsrMatrix<i64>| W::extract(m) - 2 * weighted(m);
        for m in values() {
            assert_eq!(W::extend(&m, W::extract), m, "extend(extract) = id");
            if !m.values().is_empty() {
                let first = W::extract(&W::extend(&m, weighted));
                assert_eq!(first, weighted(&m), "extract . extend(f) = f");
            }
            assert_eq!(
                W::extend(&W::extend(&m, weighted), g),
                W::extend(&m, |v| g(&W::extend(v, weighted))),
                "extend(g) . extend(f) = extend(g . extend(f))"
            );
        }
    }
}
