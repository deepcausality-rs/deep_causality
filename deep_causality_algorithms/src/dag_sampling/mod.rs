/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Clique-Picking counting of acyclic moral orientations (AMOs).
//!
//! A polynomial-time, dependency-free port of the Wienöbst–Bannach–Liśkiewicz
//! "Clique-Picking" counter (AAAI 2021; the algorithm behind the `cliquepicking`
//! package) for the number of acyclic moral orientations of a chordal undirected
//! graph — equivalently, the size of the Markov equivalence class a CPDAG's
//! undirected (chain-component) part represents.
//!
//! ## What this computes
//!
//! For a chordal undirected graph, every acyclic moral orientation corresponds to
//! one member of the represented Markov equivalence class. A CPDAG decomposes into
//! compelled arcs plus chain components (the connected components of its
//! undirected subgraph, each chordal); the class size is the product of the AMO
//! counts of those components. This module counts that quantity.
//!
//! ## Relationship to `brcd::brcd_mec`
//!
//! [`brcd::brcd_mec::mec_size`](crate::brcd::brcd_mec::mec_size) computes the same
//! number by **exact enumeration**, capped at `MEC_ENUM_BOUND = 100_000`. This
//! module is a **polynomial-time** alternative that never enumerates, so it scales
//! to classes far beyond that bound (subject to the count type's exactness ceiling
//! — see *Exactness ceiling of the count type* below); it is validated to match the
//! enumerator exactly on every class small enough for the enumerator to handle.
//!
//! ## Counting and sampling
//!
//! [`mec_size`] counts the class. [`sample_dag`] draws a uniform member of it over
//! the same clique-tree machinery.
//!
//! ## Generic count type
//!
//! The reference counts in `num_bigint::BigUint`. To stay dependency-free, the
//! count type here is a generic `T: RealField + FromPrimitive` (from
//! `deep_causality_num`), matching the BRCD numeric bound. It instantiates at
//! `f64` and at the higher-precision `deep_causality_num::Float106`.
//!
//! ## Exactness ceiling of the count type
//!
//! The count is carried in a floating-point `T`, so it is **exact only up to the
//! mantissa width of `T`**: `2^53` for `f64`, `~2^106` for `Float106`. Beyond
//! that, the inclusion–exclusion (which subtracts, see `combinatorics::rho`)
//! rounds and may cancel, and the returned integer can be off by one or more with
//! no error or saturation signal. Classes large enough to exceed `2^53` are far
//! larger than `MEC_ENUM_BOUND`, so the enumerator cannot cross-check them either.
//! Callers that may encounter such classes should instantiate at `Float106` (exact
//! to `~2^106`); the `f64` path is intended for classes within the `2^53` ceiling.
//!
//! ## Precondition
//!
//! The input is a CPDAG. [`mec_size`], [`sample_dag`] and [`representative_dag`]
//! refuse a component that is not chordal and a cycle of arcs. They do not check
//! that the arcs are closed under the Meek rules, and an input that is not closed
//! gives a wrong count. [`count_amos`] and [`count_chordal`] check nothing.
//!
//! ## Range
//!
//! A clique on `n` vertices has `n!` orientations, which exceeds `f64` from `n = 171`
//! and `f32` from `n = 35`. [`mec_size`] and [`sample_dag`] then return
//! [`BrcdErrorEnum::Overflow`]; [`count_amos`] and [`count_chordal`] return a value
//! that is not finite.

mod chordal;
mod clique_tree;
mod combinatorics;
mod count;
mod graph;
mod index_set;
#[cfg(test)]
mod index_set_tests;
mod lazy_tokens;
mod memoization;
mod sample;
mod utils;

pub use count::{count_amos, count_chordal};
pub use graph::Graph;
pub use sample::{representative_dag, sample_dag};

use crate::causal_discovery::brcd::brcd_error::{BrcdError, BrcdErrorEnum};
use crate::dag_sampling::graph::Graph as InternalGraph;
use crate::dag_sampling::sample::validate_cpdag;
use deep_causality_algebra::RealField;
use deep_causality_num::FromPrimitive;
use deep_causality_topology::MixedGraph;

/// Returns the size of the Markov equivalence class of `graph`'s undirected
/// (chain-component) structure: the number of acyclic moral orientations of its
/// undirected subgraph, as a value of `T`.
///
/// This is the polynomial-time Clique-Picking drop-in alternative to
/// [`brcd::brcd_mec::mec_size`](crate::brcd::brcd_mec::mec_size) for the
/// undirected part. It counts AMOs without enumerating them, so unlike the
/// enumerator it has no class-size bound.
///
/// The result is exact only up to `T`'s mantissa width (`2^53` for `f64`,
/// `~2^106` for `Float106`); above that the count rounds silently. Instantiate at
/// `Float106` when the class may exceed `2^53`. See the module-level documentation
/// (*Exactness ceiling of the count type*).
///
/// The undirected edges are read via the same accessors the BRCD code uses
/// (`undirected_edges`, `undirected_neighbors`, `num_vertices`); directed arcs are
/// ignored (they are compelled and orient deterministically, contributing a
/// factor of one). Vertices incident to no undirected edge contribute a factor of
/// one as well.
///
/// # Errors
///
/// * [`BrcdErrorEnum::NotACpdag`] if any edge is bidirected or partially oriented, or a chain
///   component is not chordal. The count is defined only on chordal components.
/// * [`BrcdErrorEnum::NotAcyclic`] if the arc projection contains a cycle.
/// * [`BrcdErrorEnum::Overflow`] if the count leaves the range of `T`.
pub fn mec_size<T: RealField + FromPrimitive, N>(graph: &MixedGraph<N>) -> Result<T, BrcdError> {
    validate_cpdag(graph)?;
    let n = graph.num_vertices();
    // Build the internal undirected graph over all vertices. Isolated vertices
    // become singleton components (AMO count 1), so they are neutral in the
    // product — matching brcd_mec, which simply skips them.
    let edges: Vec<(usize, usize)> = graph.undirected_edges();
    let g = InternalGraph::from_edge_list(edges, n);
    let count = count_chordal::<T>(&g);
    if !count.is_finite() {
        return Err(BrcdError(BrcdErrorEnum::Overflow));
    }
    Ok(count)
}
