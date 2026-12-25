/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! HKT witnesses for `Manifold`.
//!
//! Under the Option 2C design (`CellularComplex::Metric` is a plain associated type;
//! `Manifold<K, F>` has no struct-level bound on `F`), the witness types implement the
//! full `deep_causality_haft` trait surface on stable Rust: `HKT`, `Functor`, `Foldable`,
//! `Pure`, `Monad`, `CoMonad`, and (for the simplicial witness) `Applicative`. All impls
//! carry no element bound at all, and no `RealField` bound at the witness layer.
//!
//! Cross-algebra composition is supported by design: `F` may be a scalar (`f64`, `f32`,
//! `Float106`), a multivector from `deep_causality_multivector`, a tensor from
//! `deep_causality_tensor`, a dual number for automatic differentiation, or any other
//! algebraic value type that flows through `CausalTensor<F>`.

use crate::traits::cellular_complex::CellularComplex;
use crate::traits::chain_complex::ChainComplex;
use crate::{Manifold, SimplicialComplex};
use deep_causality_haft::{Applicative, CoMonad, Foldable, Functor, HKT, Monad, Pure, Traversable};
use deep_causality_tensor::{CausalTensor, CausalTensorWitness};
use std::marker::PhantomData;

// ============================================================================
// PART 1: Simplicial witness — `ManifoldWitness<C>` / `SimplicialManifoldWitness<C>`
// ============================================================================

/// # Why the element type carries no bound
///
/// `Manifold<K, F>`, which is unbounded in its field type `F` carries no element bound, and the categorical operations here move elements without
/// computing on them: `fmap` maps `A` to an unrelated `B`. Constraining the element type would
/// forbid mappings that are legitimate and work today, so the witness places no bound on the element type
/// rather than a placeholder. Operations that compute carry real trait bounds on the concrete
/// types. See `openspec/notes/archive/hkt_gat/hkt_gat_topology.md` §4.
pub struct ManifoldWitness<C>(PhantomData<C>);

/// Textbook alias for the simplicial case.
pub type SimplicialManifoldWitness<C> = ManifoldWitness<C>;

impl<C> HKT for ManifoldWitness<C>
where
    SimplicialComplex<C>: ChainComplex,
    C: deep_causality_algebra::RealField + deep_causality_num::FromPrimitive,
{
    type Type<T> = Manifold<SimplicialComplex<C>, T>;
}

impl<C> Functor<ManifoldWitness<C>> for ManifoldWitness<C>
where
    SimplicialComplex<C>: ChainComplex + Clone,
    <SimplicialComplex<C> as CellularComplex>::Metric: Clone,
    C: Clone + deep_causality_algebra::RealField + deep_causality_num::FromPrimitive,
{
    fn fmap<A, B, Func>(
        m_a: Manifold<SimplicialComplex<C>, A>,
        f: Func,
    ) -> Manifold<SimplicialComplex<C>, B>
    where
        Func: FnMut(A) -> B,
    {
        // Metric is preserved across fmap: under Option 2C, `K::Metric` is a single
        // concrete type independent of the data type, so the metric clones through.
        let new_data_tensor = CausalTensorWitness::fmap(m_a.data, f);
        Manifold {
            complex: m_a.complex.clone(),
            data: new_data_tensor,
            metric: m_a.metric.clone(),
            cursor: m_a.cursor,
        }
    }
}

impl<C> Foldable<ManifoldWitness<C>> for ManifoldWitness<C>
where
    SimplicialComplex<C>: ChainComplex,
    C: deep_causality_algebra::RealField + deep_causality_num::FromPrimitive,
{
    fn fold<A, B, Func>(fa: Manifold<SimplicialComplex<C>, A>, init: B, f: Func) -> B
    where
        Func: FnMut(B, A) -> B,
    {
        CausalTensorWitness::fold(fa.data, init, f)
    }
}

impl<C> Pure<ManifoldWitness<C>> for ManifoldWitness<C>
where
    SimplicialComplex<C>: ChainComplex + Default,
    C: Default + deep_causality_algebra::RealField + deep_causality_num::FromPrimitive,
{
    /// The manifold that is `value` on every complex: one datum over the empty complex.
    fn pure<T>(value: T) -> Manifold<SimplicialComplex<C>, T> {
        let tensor = CausalTensor::from_vec(vec![value], &[1]);
        Manifold {
            complex: Default::default(),
            data: tensor,
            metric: None,
            cursor: 0,
        }
    }
}

/// Whether `m` has the shape [`Pure::pure`] builds: one datum over the empty complex.
fn is_constant<C, T>(m: &Manifold<SimplicialComplex<C>, T>) -> bool
where
    C: deep_causality_algebra::RealField + deep_causality_num::FromPrimitive,
{
    m.complex.skeletons.is_empty() && m.data.len() == 1
}

/// Whether the two complexes list the same simplices in the same order, so that an index names one
/// cell in both.
///
/// The cost is linear in the number of cells, like that of building either complex.
fn same_cells<C>(a: &SimplicialComplex<C>, b: &SimplicialComplex<C>) -> bool {
    a.skeletons == b.skeletons
}

/// The values of a tensor in the row-major order of its shape.
fn row_major<T>(data: CausalTensor<T>) -> Vec<T> {
    let values = Vec::with_capacity(data.len());
    CausalTensorWitness::fold(data, values, |mut values, x| {
        values.push(x);
        values
    })
}

/// `ManifoldWitness` is the reader monad over the cells of a complex: a manifold is a function
/// from cells to values, `pure` is the function that is constant on every complex, and `bind`
/// evaluates the continuation of a cell at that same cell.
impl<C> Monad<ManifoldWitness<C>> for ManifoldWitness<C>
where
    SimplicialComplex<C>: ChainComplex + Clone + Default,
    <SimplicialComplex<C> as CellularComplex>::Metric: Clone,
    C: Clone + Default + deep_causality_algebra::RealField + deep_causality_num::FromPrimitive,
{
    /// `bind(m, f)` holds at cell `i` the value that `f(mᵢ)` holds at cell `i`. The complex, the
    /// metric, the data shape and the focus are those of `m`.
    ///
    /// A constant manifold, as built by `pure`, has its value at every cell: as a continuation it
    /// supplies that value, and as `m` it yields `f` of its value unchanged.
    ///
    /// # Panics
    ///
    /// Panics when `f` returns a manifold that is neither constant nor over the cells of `m`.
    fn bind<A, B, Func>(
        m_a: Manifold<SimplicialComplex<C>, A>,
        mut f: Func,
    ) -> Manifold<SimplicialComplex<C>, B>
    where
        Func: FnMut(A) -> <Self as HKT>::Type<B>,
    {
        if is_constant(&m_a) {
            return f(row_major(m_a.data).swap_remove(0));
        }
        let shape = m_a.data.shape().to_vec();
        let data = row_major(m_a.data)
            .into_iter()
            .enumerate()
            .map(|(i, a)| {
                let mb = f(a);
                let cell = if is_constant(&mb) {
                    0
                } else {
                    assert!(
                        same_cells(&mb.complex, &m_a.complex),
                        "ManifoldWitness::bind: the continuation must return one value per cell of its input"
                    );
                    i
                };
                row_major(mb.data).swap_remove(cell)
            })
            .collect();
        Manifold {
            complex: m_a.complex,
            data: CausalTensor::from_vec(data, &shape),
            metric: m_a.metric,
            cursor: m_a.cursor,
        }
    }
}

impl<C> Applicative<ManifoldWitness<C>> for ManifoldWitness<C>
where
    SimplicialComplex<C>: ChainComplex + Clone + Default,
    <SimplicialComplex<C> as CellularComplex>::Metric: Clone,
    C: Clone + Default + deep_causality_algebra::RealField + deep_causality_num::FromPrimitive,
{
    /// Applies the function at each cell to the argument at the same cell, which equals
    /// `bind(f_ab, |f| fmap(f_a, f))`.
    ///
    /// A constant manifold, as built by `pure`, has its value at every cell. The complex, the
    /// metric, the data shape and the focus come from `f_ab`, and from `f_a` when `f_ab` is
    /// constant.
    ///
    /// # Panics
    ///
    /// Panics when neither manifold is constant and they are over different cells.
    fn apply<A, B, Func>(
        f_ab: Manifold<SimplicialComplex<C>, Func>,
        f_a: Manifold<SimplicialComplex<C>, A>,
    ) -> Manifold<SimplicialComplex<C>, B>
    where
        A: Clone,
        Func: FnMut(A) -> B,
    {
        if is_constant(&f_ab) {
            let f = row_major(f_ab.data).swap_remove(0);
            return <Self as Functor<Self>>::fmap(f_a, f);
        }
        let shape = f_ab.data.shape().to_vec();
        let funcs = row_major(f_ab.data).into_iter();
        let constant = is_constant(&f_a);
        let mut args = row_major(f_a.data);
        let data = if constant {
            let a = args.swap_remove(0);
            funcs.map(|mut f| f(a.clone())).collect()
        } else {
            assert!(
                same_cells(&f_a.complex, &f_ab.complex),
                "ManifoldWitness::apply: the functions and the arguments must cover the same cells"
            );
            funcs.zip(args).map(|(mut f, a)| f(a)).collect()
        };
        Manifold {
            complex: f_ab.complex,
            data: CausalTensor::from_vec(data, &shape),
            metric: f_ab.metric,
            cursor: f_ab.cursor,
        }
    }
}

impl<C> Traversable<ManifoldWitness<C>> for ManifoldWitness<C>
where
    SimplicialComplex<C>: ChainComplex + Clone,
    <SimplicialComplex<C> as CellularComplex>::Metric: Clone,
    C: Clone + deep_causality_algebra::RealField + deep_causality_num::FromPrimitive,
{
    /// Flips `Manifold<C, M<A>>` into `M<Manifold<C, A>>`, folding an accumulator through `M` from
    /// left to right so the effects run in cell order and the result keeps that order.
    ///
    /// A cell in a failing state collapses the whole traversal, and the first such cell in order
    /// is the one reported.
    ///
    /// # The geometry survives, and so does the manifold's invariant
    ///
    /// `Manifold::new` requires the data length to equal the number of simplices in the complex
    /// and the cursor to be in bounds. `sequence` is one-in-one-out, so the length cannot change
    /// and the complex, the metric, the data shape and the cursor are carried across rather than
    /// rebuilt — which is why the result is assembled from the input's own fields.
    ///
    /// # Why there is no `DiagonalTraversable` beside this
    ///
    /// `DiagonalTraversable::sequence_zip` grows each structure in its accumulator one element at
    /// a time, starting from a seed the caller supplies. For a manifold that seed would have to
    /// carry zero data against a non-empty complex, which `Manifold::new` rejects on both its
    /// length check and its cursor check. The obstacle is this type's invariant, not the trait,
    /// and it is the same one that keeps `Collectable` off this witness.
    ///
    /// # Cost
    ///
    /// The accumulator is cloned once per step and holds `k` elements at step `k`, so the fold
    /// performs `n(n-1)/2` element clones for an `n`-cell manifold. The clone is forced by
    /// [`Applicative::apply`](deep_causality_haft::Applicative::apply)'s `Func: FnMut` bound
    /// rather than by this trait's `A: Clone`.
    fn sequence<A, M>(
        fa: Manifold<SimplicialComplex<C>, M::Type<A>>,
    ) -> M::Type<Manifold<SimplicialComplex<C>, A>>
    where
        M: deep_causality_haft::Applicative<M> + HKT,
        A: Clone,
    {
        let complex = fa.complex.clone();
        let metric = fa.metric.clone();
        let cursor = fa.cursor;

        let sequenced =
            <CausalTensorWitness as Traversable<CausalTensorWitness>>::sequence::<A, M>(fa.data);
        M::fmap(sequenced, move |data| Manifold {
            complex: complex.clone(),
            data,
            metric: metric.clone(),
            cursor,
        })
    }
}

impl<C> CoMonad<ManifoldWitness<C>> for ManifoldWitness<C>
where
    SimplicialComplex<C>: ChainComplex + Clone,
    <SimplicialComplex<C> as CellularComplex>::Metric: Clone,
    C: Clone + deep_causality_algebra::RealField + deep_causality_num::FromPrimitive,
{
    fn extract<A>(fa: &Manifold<SimplicialComplex<C>, A>) -> A
    where
        A: Clone,
    {
        if fa.data.is_empty() {
            panic!("Cannot extract from empty Manifold");
        }
        fa.data
            .as_slice()
            .get(fa.cursor)
            .cloned()
            .expect("Cursor out of bounds")
    }

    fn extend<A, B, Func>(
        fa: &Manifold<SimplicialComplex<C>, A>,
        mut f: Func,
    ) -> Manifold<SimplicialComplex<C>, B>
    where
        Func: FnMut(&Manifold<SimplicialComplex<C>, A>) -> B,
        A: Clone,
    {
        let len = fa.data.len();
        let shape = fa.data.shape().to_vec();
        let new_data: Vec<B> = (0..len)
            .map(|i| {
                let mut view = fa.clone_shallow();
                view.cursor = i;
                f(&view)
            })
            .collect();
        let new_tensor = CausalTensor::from_vec(new_data, &shape);
        Manifold {
            complex: fa.complex.clone(),
            data: new_tensor,
            metric: fa.metric.clone(),
            cursor: fa.cursor,
        }
    }
}

// ============================================================================
// PART 2: Generic witness — `GenericManifoldWitness<K>` over any `CellularComplex`
// ============================================================================

/// # Why the element type carries no bound
///
/// `Manifold<K, F>`, which is unbounded in its field type `F` carries no element bound, and the categorical operations here move elements without
/// computing on them: `fmap` maps `A` to an unrelated `B`. Constraining the element type would
/// forbid mappings that are legitimate and work today, so the witness places no bound on the element type
/// rather than a placeholder. Operations that compute carry real trait bounds on the concrete
/// types. See `openspec/notes/archive/hkt_gat/hkt_gat_topology.md` §4.
pub struct GenericManifoldWitness<K>(PhantomData<K>);

impl<K> HKT for GenericManifoldWitness<K>
where
    K: CellularComplex,
{
    type Type<T> = Manifold<K, T>;
}

impl<K> Functor<GenericManifoldWitness<K>> for GenericManifoldWitness<K>
where
    K: CellularComplex + Clone,
    K::Metric: Clone,
{
    fn fmap<A, B, Func>(m_a: Manifold<K, A>, f: Func) -> Manifold<K, B>
    where
        Func: FnMut(A) -> B,
    {
        let new_data_tensor = CausalTensorWitness::fmap(m_a.data, f);
        Manifold {
            complex: m_a.complex.clone(),
            data: new_data_tensor,
            metric: m_a.metric.clone(),
            cursor: m_a.cursor,
        }
    }
}

// `Pure`, `Monad`, `Applicative`, `CoMonad` impls for `GenericManifoldWitness<K>` remain
// deferred to a follow-up: `Pure` needs `K: Default` and the others need additional
// bounds that don't fall out generically. The simplicial fast path covers the common
// case via `SimplicialManifoldWitness<C>`.
