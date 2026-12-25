/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Gram matrices of edge vectors, computed from edge lengths together with their rounding.

use deep_causality_algebra::RealField;

/// The Gram matrix of some edge vectors of a simplex. Each entry carries a bound on how far it can
/// be from the exact value for edge lengths that round to the given ones.
///
/// The matrix is reduced by symmetric elimination, and the bounds follow every step. An entry
/// larger than its bound has a definite sign, whatever the size of the other entries, so a short
/// direction next to a long one is judged by its own rounding.
pub(super) struct Gram<R> {
    pub(super) value: Vec<Vec<R>>,
    pub(super) bound: Vec<Vec<R>>,
}

impl<R: RealField> Gram<R> {
    /// The Gram matrix of the vectors `tail → head` for the given pairs of vertices, where
    /// `length(a, b)` is the distance between two vertices:
    /// `ab · cd = (|ad|² + |bc|² - |ac|² - |bd|²) / 2`.
    pub(super) fn new(edges: &[(usize, usize)], length: impl Fn(usize, usize) -> R) -> Self {
        let two = R::one() + R::one();
        let square = |a: usize, b: usize| length(a, b) * length(a, b);
        let entry = |&(a, b): &(usize, usize), &(c, d): &(usize, usize)| {
            let (ad, bc, ac, bd) = (square(a, d), square(b, c), square(a, c), square(b, d));
            let (d, e) = (ad - ac, bc - bd);
            let value = (d + e) / two;
            // A rounding of ε/2 in every length moves the value by half the sum of the squares
            // times ε. The squares, the differences and their sum each round by ε/2 of their size.
            let sum = ad + bc + ac + bd;
            let halves = sum + value.abs() + (sum + d.abs() + e.abs()) / two;
            let bound = R::epsilon() * halves / two;
            (value, bound)
        };
        let (value, bound) = edges
            .iter()
            .map(|e| edges.iter().map(|f| entry(e, f)).unzip())
            .unzip();
        Self { value, bound }
    }

    pub(super) fn len(&self) -> usize {
        self.value.len()
    }

    /// Entry `(i, j)` and the bound on its error.
    pub(super) fn entry(&self, i: usize, j: usize) -> (R, R) {
        (self.value[i][j], self.bound[i][j])
    }

    /// Projects the other vectors onto the complement of vector `i` and removes it. The vectors
    /// behind it move up by one. Entry `(i, i)` must exceed its bound.
    pub(super) fn eliminate(&mut self, i: usize) {
        let mut row = self.value.remove(i);
        let mut row_bound = self.bound.remove(i);
        let pivot = row.remove(i);
        let pivot_bound = row_bound.remove(i);
        // The smallest magnitude the pivot can have.
        let least = pivot.abs() - pivot_bound;
        for (j, (values, bounds)) in self.value.iter_mut().zip(&mut self.bound).enumerate() {
            values.remove(i);
            bounds.remove(i);
            for (k, (value, bound)) in values.iter_mut().zip(bounds).enumerate() {
                let (a, b) = (row[j].abs(), row[k].abs());
                let change = row[j] * row[k] / pivot;
                *value -= change;
                let factors = a * row_bound[k] + b * row_bound[j] + row_bound[j] * row_bound[k];
                let arithmetic = R::epsilon() * (change.abs() + value.abs());
                *bound += (factors + change.abs() * pivot_bound) / least + arithmetic;
            }
        }
    }

    /// The numbers of positive, negative and vanishing directions (Sylvester's inertia). A
    /// direction counts as vanishing when rounding hides its sign.
    pub(super) fn inertia(mut self) -> (usize, usize, usize) {
        let (mut positive, mut negative) = (0, 0);
        while let Some((i, is_positive)) = self.definite_vector() {
            if is_positive {
                positive += 1;
            } else {
                negative += 1;
            }
            self.eliminate(i);
        }
        (positive, negative, self.len())
    }

    /// A vector whose square has a definite sign, and whether that sign is positive. The largest
    /// square is taken, unless a product exceeds it. The sum or the difference of the two vectors
    /// of that product then has a larger square and replaces the first of them.
    fn definite_vector(&mut self) -> Option<(usize, bool)> {
        let n = self.len();
        let mut square: Option<(usize, R)> = None;
        let mut product: Option<(usize, usize, R)> = None;
        for i in 0..n {
            for j in i..n {
                let (value, bound) = self.entry(i, j);
                let size = value.abs();
                if size <= bound || size.is_nan() {
                    continue;
                }
                if i == j {
                    if square.is_none_or(|(_, largest)| size > largest) {
                        square = Some((i, size));
                    }
                } else if product.is_none_or(|(_, _, largest)| size > largest) {
                    product = Some((i, j, size));
                }
            }
        }
        if let Some((i, j, size)) = product
            && square.is_none_or(|(_, largest)| size > largest)
        {
            let (zero, two) = (R::zero(), R::one() + R::one());
            let ((ii, ii_bound), (jj, jj_bound)) = (self.entry(i, i), self.entry(j, j));
            let (ij, ij_bound) = self.entry(i, j);
            let sum_is_larger = (ii + jj >= zero) == (ij > zero);
            let combined = if sum_is_larger {
                ii + jj + two * ij
            } else {
                ii + jj - two * ij
            };
            let arithmetic = R::epsilon() * (ii.abs() + jj.abs() + two * size);
            let bound = ii_bound + jj_bound + two * ij_bound + arithmetic;
            if combined.abs() > bound {
                for k in (0..n).filter(|&k| k != i) {
                    let ((ik, ik_bound), (jk, jk_bound)) = (self.entry(i, k), self.entry(j, k));
                    let value = if sum_is_larger { ik + jk } else { ik - jk };
                    let bound = ik_bound + jk_bound + R::epsilon() * value.abs();
                    (self.value[i][k], self.value[k][i]) = (value, value);
                    (self.bound[i][k], self.bound[k][i]) = (bound, bound);
                }
                (self.value[i][i], self.bound[i][i]) = (combined, bound);
                return Some((i, combined > zero));
            }
        }
        square.map(|(i, _)| (i, self.value[i][i] > R::zero()))
    }
}

/// The shortest edges that connect the vertices `0..count` (Prim's algorithm). Their vectors are a
/// basis of the simplex in which close vertices are compared with each other and not across a long
/// edge, whose rounding would hide their distance.
pub(super) fn shortest_tree<R: RealField>(
    count: usize,
    length: impl Fn(usize, usize) -> R,
) -> Vec<(usize, usize)> {
    let mut open: Vec<(usize, usize)> = (1..count).map(|v| (0, v)).collect();
    let mut tree = Vec::with_capacity(open.len());
    while !open.is_empty() {
        let shortest = (1..open.len()).fold(0, |best, k| {
            let ((a, b), (c, d)) = (open[k], open[best]);
            if length(a, b) < length(c, d) { k } else { best }
        });
        let (from, reached) = open.swap_remove(shortest);
        for (tail, head) in &mut open {
            if length(reached, *head) < length(*tail, *head) {
                *tail = reached;
            }
        }
        tree.push((from, reached));
    }
    tree
}
