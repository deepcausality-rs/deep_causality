/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The linear conditions a constrained projection imposes on the edges it may change: the vanishing
//! divergence at the vertices and the cut-face rows of the no-slip condition.
//!
//! The projection solves for one multiplier per condition, so the rows it receives must be linearly
//! independent of each other and of the divergence. [`ConstraintGraph::independent_rows`] selects
//! such a subset of the rows; a row it leaves out follows from the conditions that stay. It also
//! reports whether the values on the fixed edges admit a field at all.
//!
//! With the edge masses `M`, a combination of rows follows from the divergence when it equals `M dφ`
//! on the free edges. Where no row has an entry, `φ` is constant along the free edges, so `φ` takes
//! one value per group of vertices that these edges join. This leaves a small system on the edges of
//! the rows, whatever the size of the lattice.

use alloc::collections::VecDeque;
use alloc::vec;
use alloc::vec::Vec;

use deep_causality_topology::{ChainComplex, CutFaceConstraint, LatticeComplex};

use crate::solvers::dec::DecNsScalar;

/// The free edges of a projection, and the vertices where it holds the divergence at zero.
pub(in crate::solvers::dec) struct ConstraintGraph<'a, R> {
    mass: &'a [R],
    /// The vertices `[tail, head]` of each edge.
    ends: Vec<[usize; 2]>,
    /// The edges the projection may change.
    free: Vec<bool>,
    /// The vertices with a divergence condition.
    conserving: Vec<bool>,
    reference: &'a [usize],
}

/// A linear condition `Σ entriesₑ·√Mₑ·uₑ = value` of unit norm; the entries refer to the columns of
/// [`Elimination`].
struct Condition<R> {
    entries: Vec<(usize, R)>,
    value: R,
}

impl<'a, R: DecNsScalar> ConstraintGraph<'a, R> {
    /// The graph of a projection that holds the edges `fixed` and, with a non-empty `reference`,
    /// leaves the divergence open at those vertices and at every vertex no free edge joins to them.
    pub(in crate::solvers::dec) fn new<const D: usize>(
        complex: &LatticeComplex<D, R>,
        mass: &'a [R],
        fixed: impl IntoIterator<Item = usize>,
        reference: &'a [usize],
    ) -> Self {
        let mut free: Vec<bool> = mass.iter().map(|&m| m > R::zero()).collect();
        fixed.into_iter().for_each(|e| free[e] = false);

        // An edge that closes on itself (a periodic axis of one cell) has no entry.
        let mut ends = vec![[usize::MAX; 2]; free.len()];
        let mut touched = vec![false; complex.num_cells(0)];
        let boundary = complex.boundary_matrix(1);
        for (vertex, range) in boundary.row_indices().windows(2).enumerate() {
            for entry in range[0]..range[1] {
                let edge = boundary.col_indices()[entry];
                ends[edge][usize::from(boundary.values()[entry] > 0)] = vertex;
                touched[vertex] |= free[edge];
            }
        }
        let mut graph = Self {
            mass,
            ends,
            free,
            conserving: touched,
            reference,
        };
        if !reference.is_empty() {
            let mut live = vec![false; graph.conserving.len()];
            for &(vertex, _) in &graph.tree(reference) {
                live[vertex] = true;
            }
            reference.iter().for_each(|&v| live[v] = false);
            for (conserving, live) in graph.conserving.iter_mut().zip(live) {
                *conserving &= live;
            }
        }
        graph
    }

    /// The ends of `edge`, with the sign its flow enters the divergence with.
    fn signed_ends(&self, edge: usize) -> impl Iterator<Item = (usize, R)> {
        let [tail, head] = self.ends[edge];
        [(tail, -R::one()), (head, R::one())]
            .into_iter()
            .filter(|&(vertex, _)| vertex != usize::MAX)
    }

    /// The vertices the free edges join to `roots`, each after the vertex it was reached from,
    /// with the edge to that vertex.
    fn tree(&self, roots: &[usize]) -> Vec<(usize, Option<usize>)> {
        let mut incident = vec![Vec::new(); self.conserving.len()];
        for edge in (0..self.free.len()).filter(|&e| self.free[e]) {
            self.signed_ends(edge)
                .for_each(|(vertex, _)| incident[vertex].push(edge));
        }
        let mut seen = vec![false; incident.len()];
        roots.iter().for_each(|&root| seen[root] = true);
        let mut order: Vec<_> = roots.iter().map(|&root| (root, None)).collect();
        let mut queue: VecDeque<usize> = roots.iter().copied().collect();
        while let Some(vertex) = queue.pop_front() {
            for &edge in &incident[vertex] {
                for (next, _) in self.signed_ends(edge) {
                    if !seen[next] {
                        seen[next] = true;
                        order.push((next, Some(edge)));
                        queue.push_back(next);
                    }
                }
            }
        }
        order
    }

    /// The groups of vertices joined by the free edges `keep` admits: one representative per vertex.
    fn groups(&self, keep: impl Fn(usize) -> bool) -> Vec<usize> {
        let mut parent: Vec<usize> = (0..self.conserving.len()).collect();
        for edge in (0..self.free.len()).filter(|&e| self.free[e] && keep(e)) {
            let [tail, head] = self.ends[edge];
            if tail != usize::MAX && head != usize::MAX {
                let (a, b) = (root(&mut parent, tail), root(&mut parent, head));
                parent[a.max(b)] = a.min(b);
            }
        }
        (0..parent.len()).map(|v| root(&mut parent, v)).collect()
    }

    /// The rows of `rows`, in their order, that are independent of the divergence and of each other,
    /// and whether the values `fixed` of the fixed edges admit a field that meets every condition. A
    /// fixed edge without a value is at rest.
    ///
    /// Of several rows that depend on each other, a row that is nearly dependent on the others is the
    /// one to leave out: next to them, it would make the projection singular to working accuracy. The
    /// rows that stand out most are therefore admitted first, in passes with a falling bound.
    pub(in crate::solvers::dec) fn independent_rows(
        &self,
        rows: Vec<CutFaceConstraint<R>>,
        fixed: &[(usize, R)],
    ) -> (Vec<CutFaceConstraint<R>>, bool) {
        let mut column = vec![usize::MAX; self.free.len()];
        let mut edges = Vec::new();
        for &(edge, _) in rows.iter().flat_map(|r| r.entries()) {
            if self.free[edge] && column[edge] == usize::MAX {
                column[edge] = edges.len();
                edges.push(edge);
            }
        }
        let mut value = vec![R::zero(); self.free.len()];
        fixed.iter().for_each(|&(edge, u)| value[edge] = u);

        // One divergence condition per group; `φ` is zero on a group that holds a vertex without one.
        let group = self.groups(|e| column[e] == usize::MAX);
        let mut open = vec![false; group.len()];
        for vertex in (0..group.len()).filter(|&v| !self.conserving[v]) {
            open[group[vertex]] = true;
        }
        let mut flow = vec![(Vec::new(), Vec::new()); group.len()];
        let fixed_edges = fixed.iter().map(|&(edge, _)| edge);
        for edge in edges.iter().copied().chain(fixed_edges) {
            let [tail, head] = self.ends[edge];
            if tail != usize::MAX && head != usize::MAX && group[tail] == group[head] {
                continue;
            }
            for (vertex, sign) in self.signed_ends(edge) {
                let (entries, values) = &mut flow[group[vertex]];
                if open[group[vertex]] {
                    continue;
                } else if self.free[edge] {
                    entries.push((column[edge], sign * self.mass[edge].sqrt()));
                } else {
                    values.push(-sign * self.mass[edge] * value[edge]);
                }
            }
        }

        let mut elimination = Elimination::new(edges.len());
        for (entries, values) in flow {
            if !entries.is_empty() || !values.is_empty() {
                elimination.admit(entries, &values, tolerance());
            }
        }
        let mut kept = vec![false; rows.len()];
        let mut open: Vec<usize> = (0..rows.len()).collect();
        let eighth = R::one() / R::from_usize(8).expect("8 lifts into R");
        let mut least = eighth;
        while !open.is_empty() {
            least = max(least, tolerance());
            open.retain(|&i| {
                let (mut entries, mut values) = (Vec::new(), vec![rows[i].target()]);
                for &(edge, w) in rows[i].entries() {
                    if self.free[edge] {
                        entries.push((column[edge], w / self.mass[edge].sqrt()));
                    } else {
                        values.push(-w * value[edge]);
                    }
                }
                let left = elimination.admit(entries, &values, least);
                kept[i] = left > least;
                left > tolerance() && !kept[i]
            });
            least *= eighth;
        }
        let rows = rows.into_iter().zip(kept);
        let rows = rows.filter(|&(_, kept)| kept).map(|(row, _)| row);
        (rows.collect(), elimination.is_consistent())
    }

    /// Whether every flow `inflow` prescribes can leave. A vertex where no free edge leads to a
    /// reference has no divergence condition, so the projection does not notice a flow that ends
    /// there. `outer` tells the vertices on the face the flow enters through.
    pub(in crate::solvers::dec) fn drains(
        &self,
        inflow: &[(usize, R)],
        outer: impl Fn(usize, usize) -> bool,
    ) -> bool {
        let group = self.groups(|_| true);
        let mut net = vec![(R::zero(), R::zero()); group.len()];
        let mut entered = vec![false; group.len()];
        self.reference
            .iter()
            .for_each(|&v| entered[group[v]] = true);
        for &(edge, u) in inflow {
            for (vertex, sign) in self.signed_ends(edge) {
                let flux = self.mass[edge] * u;
                let (sum, size) = &mut net[group[vertex]];
                *sum += sign * flux;
                *size += flux.abs();
                entered[group[vertex]] |= outer(edge, vertex);
            }
        }
        net.iter()
            .zip(entered)
            .all(|(&(sum, size), entered)| entered || sum.abs() <= tolerance::<R>() * size)
    }

    /// A flow on the free edges that takes up what the values `fixed` leave of the divergence, as
    /// `(edge, value)`. Empty when they leave nothing beyond rounding.
    pub(in crate::solvers::dec) fn balancing_flow(&self, fixed: &[(usize, R)]) -> Vec<(usize, R)> {
        let mut excess = vec![(R::zero(), R::zero()); self.conserving.len()];
        for &(edge, u) in fixed {
            for (vertex, sign) in self.signed_ends(edge) {
                let flux = self.mass[edge] * u;
                excess[vertex].0 += sign * flux;
                excess[vertex].1 += flux.abs();
            }
        }
        let mut excess: Vec<R> = excess
            .into_iter()
            .zip(&self.conserving)
            .map(|((sum, size), &conserving)| {
                if conserving && sum.abs() > tolerance::<R>() * size {
                    sum
                } else {
                    R::zero()
                }
            })
            .collect();
        let unbalanced = |excess: &[R]| excess.iter().position(|&x| x != R::zero());
        let mut flow = Vec::new();
        while let Some(vertex) = unbalanced(&excess) {
            let tree = if self.reference.is_empty() {
                self.tree(&[vertex])
            } else {
                self.tree(self.reference)
            };
            for &(vertex, edge) in tree.iter().rev() {
                let carried = core::mem::replace(&mut excess[vertex], R::zero());
                if let Some(edge) = edge.filter(|_| carried != R::zero()) {
                    for (end, sign) in self.signed_ends(edge) {
                        if end == vertex {
                            flow.push((edge, -sign * carried / self.mass[edge]));
                        } else {
                            excess[end] += carried;
                        }
                    }
                }
            }
        }
        flow
    }
}

fn root(parent: &mut [usize], mut vertex: usize) -> usize {
    while parent[vertex] != vertex {
        parent[vertex] = parent[parent[vertex]];
        vertex = parent[vertex];
    }
    vertex
}

/// The relative size that counts as zero, for a prescribed value and for what the elimination leaves
/// of a condition of unit norm: `√ε`. The projection solves with the products of the conditions, so
/// it sees the square of what is left and cannot resolve less. A row left out for it is met to that
/// accuracy.
fn tolerance<R: DecNsScalar>() -> R {
    R::epsilon().sqrt()
}

/// Gaussian elimination that takes one condition at a time and pivots on its largest entry.
///
/// The conditions touch a few neighbouring edges each, so the reduced ones stay short. The
/// eliminations of `deep_causality_linear` need the dense matrix, and their threshold grows with its
/// size, which exceeds one for `BFloat16`.
struct Elimination<R> {
    /// Reduced conditions with their pivot column, in the order they were admitted.
    pivots: Vec<(usize, Condition<R>)>,
    work: Vec<R>,
    /// The largest value of a condition, and the largest mismatch of one that follows from others.
    scale: R,
    mismatch: R,
}

impl<R: DecNsScalar> Elimination<R> {
    fn new(columns: usize) -> Self {
        Self {
            pivots: Vec::new(),
            work: vec![R::zero(); columns],
            scale: R::zero(),
            mismatch: R::zero(),
        }
    }

    /// The largest entry that the conditions before it leave of the condition `Σ entries = Σ values` of
    /// unit norm. The condition is added when that is more than `least`.
    fn admit(&mut self, entries: Vec<(usize, R)>, values: &[R], least: R) -> R {
        let largest = entries.iter().fold(R::zero(), |m, &(_, w)| max(m, w.abs()));
        let one = R::one();
        // Scaled first, so that the squares stay in range.
        let norm = if largest > R::zero() {
            let squares = entries.iter().map(|&(_, w)| (w / largest) * (w / largest));
            largest * squares.fold(R::zero(), |s, x| s + x).sqrt()
        } else {
            one
        };
        let mut value = R::zero();
        let mut size = R::zero();
        for &v in values {
            value += v / norm;
            size += v.abs() / norm;
        }
        self.scale = max(self.scale, size);
        entries.iter().for_each(|&(c, w)| self.work[c] += w / norm);

        for (pivot, condition) in &self.pivots {
            let factor = self.work[*pivot];
            if factor != R::zero() {
                for &(c, w) in &condition.entries {
                    self.work[c] -= factor * w;
                }
                self.work[*pivot] = R::zero();
                value -= factor * condition.value;
            }
        }
        let mut pivot = (0, R::zero());
        for (c, w) in self.work.iter().enumerate() {
            if w.abs() > pivot.1.abs() {
                pivot = (c, *w);
            }
        }
        let left = pivot.1.abs();
        let reduced: Vec<_> = self
            .work
            .iter_mut()
            .enumerate()
            .filter(|(_, w)| **w != R::zero())
            .map(|(c, w)| (c, core::mem::replace(w, R::zero()) / pivot.1))
            .collect();
        if left > least {
            let value = value / pivot.1;
            let entries = reduced;
            self.pivots.push((pivot.0, Condition { entries, value }));
        } else if left <= tolerance() {
            self.mismatch = max(self.mismatch, value.abs());
        }
        left
    }

    fn is_consistent(&self) -> bool {
        self.mismatch <= tolerance::<R>() * self.scale
    }
}

fn max<R: DecNsScalar>(a: R, b: R) -> R {
    if b > a { b } else { a }
}
