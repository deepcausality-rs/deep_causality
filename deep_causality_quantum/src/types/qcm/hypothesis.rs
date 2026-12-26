/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! A hypothesis: a structural candidate as a factorization, or a mechanism candidate as a channel.
//!
//! A structural candidate is the triple `{ name, ProcessFactors<R>, FactorSupports }` and nothing
//! more. Its causal structure is *derived* from a frozen graph on demand through
//! `CausalStructure::from_graph_reachability`, never stored beside the factors, so a stored
//! structure can never disagree with the factorization it describes. A mechanism candidate
//! declares no factorization; it carries the [`Channel`] it hypothesises and reaches `control`
//! without the structural checks.
//!
//! # Two interventions, one built
//!
//! A quantum causal model has two interventions and they differ. The factor `ρ_{A|Pa(A)}` is the
//! *mechanism* delivering A's input from its parents' outputs, and replacing it is the
//! mechanism-level `do()`, the classical analogue; that is [`Hypothesis::intervene_mechanism`].
//! Barrett–Lorenz–Oreshkov's canonical intervention fixes the *instrument* at the node, what
//! happens between A's input and A's output, and `predict` differs under the two. v1 supplies the
//! first only and models a probe as a factor replacement, with that consequence stated on
//! [`Hypothesis::predict`]; `intervene_instrument` is the name reserved for the second and it is
//! not built.
//!
//! # A certificate does not survive a change to what it certified
//!
//! `quantum_markov_check` measures `‖[ρ_j, ρ_k]‖_F` over the factors it is given, so its margins
//! describe the store as it stood. An intervention replaces a factor and a marginalisation traces
//! one away; both drop the certificate, and a stage that needs one runs the check again. A
//! composite of two certified parts inherits, marked `Inherited`, only when the parts' leg sets
//! are disjoint: each part's certificate covers the pairs inside that part, and a cross pair on
//! disjoint legs commutes by construction. Parts that share a leg leave the cross pair unverified,
//! so their composite carries no certificate.

use crate::QuantumError;
use crate::types::carriers::Channel;
use crate::types::decision::{Check, CheckItem, CheckReport, Factorization, Tolerance};
use crate::types::qcm::faithfulness::CausalStructure;
use crate::types::qcm::markov_freeze::{CommutatorTolerance, quantum_markov_check_report_as};
use crate::types::qcm::process_factors::{CjFactor, FactorSupports, ProcessFactors};
use crate::types::qgates::operator_linalg::{
    BoundaryWarrant, embed_on_legs, frobenius_norm, identity_matrix, partial_trace,
    partial_trace_preservation_boundary, square_dim,
};
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use deep_causality::CausableGraph;
use deep_causality_algebra::RealField;
use deep_causality_linear::vector_norm_l2;
use deep_causality_num::FromPrimitive;
use deep_causality_num_complex::Complex;
use deep_causality_tensor::{CausalTensor, Tensor};

/// A structural or mechanism candidate.
#[derive(Debug, Clone, PartialEq)]
pub struct Hypothesis<R: RealField> {
    name: String,
    candidate: Candidate<R>,
}

#[derive(Debug, Clone, PartialEq)]
enum Candidate<R: RealField> {
    Structural {
        factors: ProcessFactors<R>,
        supports: FactorSupports,
        certificate: Option<CheckReport<R>>,
    },
    Mechanism {
        channel: Channel<R>,
    },
}

/// What a marginalisation returns when its warrant holds.
///
/// The traced operator, the warrant that licensed it, and, if the factorization carried a Markov
/// certificate, that certificate's worst margin degraded by the warrant's amplification. No
/// certificate is carried: the traced model's Markov property is not what the old report stood
/// for, and a stage that needs one runs the check on the traced model.
#[derive(Debug, Clone, PartialEq)]
pub struct Marginalised<R> {
    /// `Tr_B(σ)`, on the kept legs.
    pub operator: CausalTensor<Complex<R>>,
    /// The warrant that licensed the trace, with its `√(d_B)` amplification.
    pub warrant: BoundaryWarrant<R>,
    /// The prior certificate's worst margin times the amplification, if there was a certificate.
    pub prior_margin_degraded: Option<R>,
}

impl<R> Hypothesis<R>
where
    R: RealField + FromPrimitive + Default + core::fmt::Debug,
{
    /// A structural candidate, admitted only when its supports validate against its factors.
    ///
    /// # Errors
    ///
    /// The shipped `FactorSupports::validate` error: a non-square, empty or mis-dimensioned
    /// factor, a factor on an undeclared node, or a support whose dimensions overflow.
    pub fn structural(
        name: impl Into<String>,
        factors: ProcessFactors<R>,
        supports: FactorSupports,
    ) -> Result<Self, QuantumError> {
        supports.validate(&factors)?;
        Ok(Self {
            name: name.into(),
            candidate: Candidate::Structural {
                factors,
                supports,
                certificate: None,
            },
        })
    }

    /// A structural candidate whose supports are derived from a **frozen** graph under the
    /// single-system-per-node convention, `support(Aᵢ) = {Aᵢ} ∪ Pa(Aᵢ)`. The factors are keyed by
    /// indices of the frozen graph, with the limit stated at `FactorSupports::from_graph`.
    ///
    /// # Errors
    ///
    /// `FactorSupports::from_graph`'s errors, an unfrozen graph or a factor keyed past
    /// `number_nodes()`, and then the validation errors of [`structural`](Self::structural).
    pub fn structural_from_graph<T, G>(
        name: impl Into<String>,
        graph: &G,
        factors: ProcessFactors<R>,
    ) -> Result<Self, QuantumError>
    where
        T: Clone,
        G: CausableGraph<T>,
    {
        let supports = FactorSupports::from_graph(graph, &factors)?;
        Self::structural(name, factors, supports)
    }

    /// A mechanism candidate: a plant modification, carried as a channel. No factorization, no
    /// derived structure, no structural checks.
    pub fn mechanism(name: impl Into<String>, channel: Channel<R>) -> Self {
        Self {
            name: name.into(),
            candidate: Candidate::Mechanism { channel },
        }
    }

    /// The name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whether this is a structural candidate.
    pub fn is_structural(&self) -> bool {
        matches!(self.candidate, Candidate::Structural { .. })
    }

    /// Whether this is a mechanism candidate.
    pub fn is_mechanism(&self) -> bool {
        matches!(self.candidate, Candidate::Mechanism { .. })
    }

    /// The factor store, for a structural candidate.
    pub fn factors(&self) -> Option<&ProcessFactors<R>> {
        match &self.candidate {
            Candidate::Structural { factors, .. } => Some(factors),
            Candidate::Mechanism { .. } => None,
        }
    }

    /// The support registry, for a structural candidate.
    pub fn supports(&self) -> Option<&FactorSupports> {
        match &self.candidate {
            Candidate::Structural { supports, .. } => Some(supports),
            Candidate::Mechanism { .. } => None,
        }
    }

    /// The channel, for a mechanism candidate.
    pub fn channel(&self) -> Option<&Channel<R>> {
        match &self.candidate {
            Candidate::Mechanism { channel } => Some(channel),
            Candidate::Structural { .. } => None,
        }
    }

    /// The Markov certificate, if one has been established for the factors as they stand.
    pub fn certificate(&self) -> Option<&CheckReport<R>> {
        match &self.candidate {
            Candidate::Structural { certificate, .. } => certificate.as_ref(),
            Candidate::Mechanism { .. } => None,
        }
    }

    fn structural_parts(&self) -> Result<(&ProcessFactors<R>, &FactorSupports), QuantumError> {
        match &self.candidate {
            Candidate::Structural {
                factors, supports, ..
            } => Ok((factors, supports)),
            Candidate::Mechanism { .. } => Err(QuantumError::CalculationError(format!(
                "hypothesis '{}' is a mechanism candidate and declares no factorization",
                self.name
            ))),
        }
    }

    /// The causal structure, derived from `graph`'s reachability over the declared systems.
    /// Derived each time; nothing is stored. The systems are indices of the frozen graph, with the
    /// limit stated at `CausalStructure::from_graph_reachability`.
    ///
    /// # Errors
    ///
    /// [`QuantumError::CalculationError`] on a mechanism candidate, and the shipped errors of
    /// `CausalStructure::from_graph_reachability`, an unfrozen graph or an out-of-range system id.
    pub fn structure<T, G>(
        &self,
        graph: &G,
        inputs: &[usize],
        outputs: &[usize],
    ) -> Result<CausalStructure, QuantumError>
    where
        T: Clone,
        G: CausableGraph<T>,
    {
        self.structural_parts()?;
        CausalStructure::from_graph_reachability::<T, G>(graph, inputs, outputs)
    }

    /// The decomposability gate: `check_c3_exclusion` on the freshly derived structure.
    ///
    /// A structure containing `C₃` is rejected with the shipped
    /// [`QuantumError::NotFaithfullyRepresentable`], which names the witnessing inputs and
    /// outputs a record could not carry; the check is exact, so it reports the obstruction rather
    /// than a margin. A structure without one returns a report whose examined count is the number
    /// of `3 × 3` blocks the search ranged over, `C(m, 3) · C(n, 3)`, so a structure too small to
    /// contain a `C₃` reads as a vacuous pass rather than a certified one.
    ///
    /// # Errors
    ///
    /// As [`structure`](Self::structure), and `NotFaithfullyRepresentable` on a `C₃`.
    pub fn check_decomposable<T, G>(
        &self,
        graph: &G,
        inputs: &[usize],
        outputs: &[usize],
    ) -> Result<CheckReport<R>, QuantumError>
    where
        T: Clone,
        G: CausableGraph<T>,
    {
        let structure = self.structure(graph, inputs, outputs)?;
        decomposability_report(&structure)
    }

    /// The causal structure the supports encode, with no graph in sight.
    ///
    /// Under the flat convention `support(A) = {A} ∪ Pa(A)`, every leg of a node's support that is
    /// itself a factor node is a parent of that node, so the supports carry the DAG and its
    /// reachability. Input `i` influences output `o` when `o` is reachable from `i` along child
    /// edges, or `i == o`. This is what lets a structural candidate be screened for
    /// decomposability without an external graph, which matters when each candidate implies a
    /// structure of its own.
    ///
    /// # Errors
    ///
    /// [`QuantumError::CalculationError`] on a mechanism candidate.
    pub fn structure_from_supports(
        &self,
        inputs: &[usize],
        outputs: &[usize],
    ) -> Result<CausalStructure, QuantumError> {
        let (factors, supports) = self.structural_parts()?;
        let nodes: BTreeSet<usize> = factors.nodes().collect();
        let children = |node: usize| -> Vec<usize> {
            nodes
                .iter()
                .copied()
                .filter(|&child| {
                    child != node
                        && supports
                            .support(child)
                            .is_some_and(|legs| legs.contains(&node))
                })
                .collect()
        };
        let out_set: BTreeSet<usize> = outputs.iter().copied().collect();
        let mut structure = CausalStructure::new(inputs, outputs);
        for &i in inputs {
            let mut seen = BTreeSet::new();
            let mut stack = vec![i];
            while let Some(node) = stack.pop() {
                if !seen.insert(node) {
                    continue;
                }
                if out_set.contains(&node) {
                    structure.add_influence(i, node);
                }
                stack.extend(children(node));
            }
        }
        Ok(structure)
    }

    /// The decomposability gate on the structure the supports encode; see
    /// [`check_decomposable`](Self::check_decomposable) for the report and the rejection.
    ///
    /// # Errors
    ///
    /// As [`structure_from_supports`](Self::structure_from_supports), and
    /// `NotFaithfullyRepresentable` on a `C₃`.
    pub fn check_decomposable_from_supports(
        &self,
        inputs: &[usize],
        outputs: &[usize],
    ) -> Result<CheckReport<R>, QuantumError> {
        let structure = self.structure_from_supports(inputs, outputs)?;
        decomposability_report(&structure)
    }

    /// The Markov check on the factors as they stand, returning the hypothesis carrying its
    /// certificate. The receiver is unchanged.
    ///
    /// # Errors
    ///
    /// [`QuantumError::CalculationError`] on a mechanism candidate, and the structural errors of
    /// `quantum_markov_check_report`. A non-commuting pair is not an error here; it is a rejecting
    /// record in the certificate, and `markov_certificate` turns it into one.
    pub fn check_markov(&self, tolerance: &CommutatorTolerance<R>) -> Result<Self, QuantumError> {
        self.check_markov_as(tolerance, Factorization::Rederived)
    }

    /// [`check_markov`](Self::check_markov) with the provenance of the factors stated, for a
    /// re-check on a composite's inherited factors.
    ///
    /// # Errors
    ///
    /// As [`check_markov`](Self::check_markov).
    pub fn check_markov_as(
        &self,
        tolerance: &CommutatorTolerance<R>,
        factorization: Factorization,
    ) -> Result<Self, QuantumError> {
        let (factors, supports) = self.structural_parts()?;
        let report = quantum_markov_check_report_as(factors, supports, tolerance, factorization)?;
        Ok(Self {
            name: self.name.clone(),
            candidate: Candidate::Structural {
                factors: factors.clone(),
                supports: supports.clone(),
                certificate: Some(report),
            },
        })
    }

    /// The normalization check: every factor traced over its node's input is the identity on
    /// the rest of its support, `Tr_{A^in} ρ_{A|Pa(A)} = 1`, so the factors make a normalised
    /// process; for a classical factor, every conditional column sums to one, and a parentless
    /// factor's trace is one.
    ///
    /// A node's own leg is the leg named by the node. Under the flat convention it is the node's
    /// one system, its input, so the trace runs over the whole leg. A leg that pairs an input with
    /// an output, as a dilation's do ([`FactorSupports::set_leg_output_dim`]), carries the factor
    /// as the identity on its output half: `ρ = X ⊗ 1_out` with `Tr_{A^in} X = 1`, so the trace
    /// over the whole leg is the output dimension `d_out` times the identity. The trace alone
    /// does not see the output half, so on a paired leg the check also measures
    /// `‖ρ − (Tr_out ρ / d_out) ⊗ 1_out‖_F`, the distance from the nearest operator that is the
    /// identity there.
    ///
    /// One `Check` per factor, `CheckItem::Index(node)`, measures `‖Tr_A ρ − d_out · 1‖_F` on a
    /// flat leg, and on a paired leg the Frobenius norm of that defect and the output-half defect
    /// together, against the state member of the tolerance family at the factor's Frobenius
    /// norm. A rejecting record is a candidate that is not a process, not an error.
    ///
    /// # Errors
    ///
    /// [`QuantumError::CalculationError`] on a mechanism candidate, and on an empty factor store,
    /// which is no process to check;
    /// [`QuantumError::DimensionMismatch`] when a node's support lacks the node's own leg, so the
    /// flat convention gives it no system to trace; and the partial trace's shape errors.
    pub fn check_normalization(&self) -> Result<CheckReport<R>, QuantumError> {
        let (factors, supports) = self.structural_parts()?;
        if factors.is_empty() {
            return Err(QuantumError::CalculationError(format!(
                "hypothesis '{}' has no factors to check for normalization",
                self.name
            )));
        }
        let mut checks = Vec::new();
        for node in factors.nodes() {
            let factor = factors.get(node).expect("node from nodes()");
            let legs = node_legs(supports, node);
            let own = legs.iter().position(|&leg| leg == node).ok_or_else(|| {
                QuantumError::DimensionMismatch(format!(
                    "hypothesis '{}': node {node}'s support {legs:?} lacks its own leg {node}",
                    self.name
                ))
            })?;
            let dims: Vec<usize> = supports.space_map(&legs).into_values().collect();
            let traced = partial_trace(factor, &dims, &[own])?;
            let d = square_dim(&traced)?;
            let d_out = supports.leg_output_dim(node);
            let output = R::from_usize(d_out).ok_or_else(|| {
                QuantumError::CalculationError(format!(
                    "an output dimension of {d_out} is not representable"
                ))
            })?;
            let target = identity_matrix::<R>(d) * Complex::new(output, R::zero());
            let trace_defect = traced - target;
            let residual = if d_out == 1 {
                frobenius_norm(&trace_defect)
            } else {
                let mut defects = trace_defect.as_slice().to_vec();
                defects.extend_from_slice(
                    output_half_defect(factor, &dims, own, d_out, output)?.as_slice(),
                );
                vector_norm_l2(&defects)
            };
            let threshold = Tolerance::<R>::state()
                .threshold(d, frobenius_norm(factor))
                .expect("the state member answers the single-operator form");
            checks.push(Check::new(CheckItem::Index(node), residual, threshold));
        }
        Ok(CheckReport::from_checks(checks))
    }

    /// `do(node ← factor)`: the mechanism-level intervention, as a keyed replacement followed by
    /// revalidation. The receiver is unchanged, and the result carries no certificate.
    ///
    /// The surgery touches one key and leaves every other factor identical. The revalidation is
    /// what makes it safe: a replacement of the wrong dimension would otherwise sit in a store
    /// that the Markov check embeds through `embed_on_legs`.
    ///
    /// # Errors
    ///
    /// [`QuantumError::CalculationError`] on a mechanism candidate;
    /// [`QuantumError::DimensionMismatch`] from `FactorSupports::validate` when the replacement's
    /// dimension disagrees with the node's declared support, or when the node has no declared
    /// support. On either the hypothesis passed in is left as it was.
    pub fn intervene_mechanism(
        &self,
        node: usize,
        factor: CjFactor<R>,
    ) -> Result<Self, QuantumError> {
        let (factors, supports) = self.structural_parts()?;
        let mut replaced = factors.clone();
        replaced.insert(node, factor);
        supports.validate(&replaced)?;
        Ok(Self {
            name: self.name.clone(),
            candidate: Candidate::Structural {
                factors: replaced,
                supports: supports.clone(),
                certificate: None,
            },
        })
    }

    /// The joint operator `σ = ∏ᵢ ρ_{Aᵢ|Pa(Aᵢ)}` on the union of the supports, built by embedding.
    ///
    /// `space_map` gives the leg-to-dimension map of the union, `embed_on_legs` lifts each factor
    /// onto it as the identity elsewhere, and the product in ascending node order is the joint
    /// operator. The evaluation stays on the full union of legs, so it invokes no partial trace
    /// and needs no warrant. For a Markov factorization the factors commute and the order is
    /// immaterial; for one that is not, the product is not a process operator and the Markov
    /// check is what says so.
    ///
    /// # Errors
    ///
    /// [`QuantumError::CalculationError`] on a mechanism candidate or an empty store, and the
    /// embedding's dimension errors.
    pub fn joint_operator(&self) -> Result<CausalTensor<Complex<R>>, QuantumError> {
        let (factors, supports) = self.structural_parts()?;
        let (union, space) = union_space(factors, supports)?;
        let mut joint: Option<CausalTensor<Complex<R>>> = None;
        for node in factors.nodes() {
            let legs = node_legs(supports, node);
            let embedded =
                embed_on_legs(factors.get(node).expect("node from nodes()"), &legs, &space)?;
            joint = Some(match joint {
                None => embedded,
                Some(acc) => acc
                    .matmul(&embedded)
                    .map_err(|e| QuantumError::CalculationError(format!("matmul: {e:?}")))?,
            });
        }
        let _ = union;
        joint.ok_or_else(|| {
            QuantumError::CalculationError(format!(
                "hypothesis '{}' has no factors to contract",
                self.name
            ))
        })
    }

    /// The ascending legs the joint operator acts on, and their dimensions.
    ///
    /// # Errors
    ///
    /// [`QuantumError::CalculationError`] on a mechanism candidate.
    pub fn legs(&self) -> Result<BTreeMap<usize, usize>, QuantumError> {
        let (factors, supports) = self.structural_parts()?;
        Ok(union_space(factors, supports)?.1)
    }

    /// Model evaluation: `Re Tr(σ · τ)` for an instrument operator `τ` on the joint space.
    ///
    /// # Errors
    ///
    /// The errors of [`joint_operator`](Self::joint_operator);
    /// [`QuantumError::DimensionMismatch`] if `instrument` is not square of the joint dimension;
    /// [`QuantumError::NonFiniteValue`] if the trace is not finite, or has a non-negligible
    /// imaginary part.
    pub fn evaluate(&self, instrument: &CausalTensor<Complex<R>>) -> Result<R, QuantumError> {
        let joint = self.joint_operator()?;
        let d = square_dim(&joint)?;
        if square_dim(instrument)? != d {
            return Err(QuantumError::DimensionMismatch(format!(
                "instrument is {} × {} but the joint operator is {} × {}",
                square_dim(instrument)?,
                square_dim(instrument)?,
                d,
                d
            )));
        }
        // Tr(σ τ) = Σ_ij σ_ij τ_ji.
        let s = joint.as_slice();
        let t = instrument.as_slice();
        let mut tr = Complex::new(R::zero(), R::zero());
        for i in 0..d {
            for j in 0..d {
                tr += s[i * d + j] * t[j * d + i];
            }
        }
        let (re, im) = (tr.re, tr.im);
        // A NaN compares false against every threshold, so the finiteness test runs first.
        if !re.is_finite() || !im.is_finite() {
            return Err(QuantumError::NonFiniteValue(format!(
                "model evaluation is not finite (re {re:?}, im {im:?})"
            )));
        }
        if im.abs() > R::epsilon().sqrt() {
            return Err(QuantumError::NonFiniteValue(format!(
                "model evaluation has a non-negligible imaginary part ({im:?})"
            )));
        }
        Ok(re)
    }

    /// `predict`: the world under the probe, evaluated. The probe is a **mechanism-level**
    /// intervention, `do(node ← factor)` through [`intervene_mechanism`](Self::intervene_mechanism),
    /// and then [`evaluate`](Self::evaluate) with `instrument`. v1 models every probe this way; a
    /// probe that is physically an instrument choice at the node is approximated by the factor
    /// replacement, and `intervene_instrument` is reserved for the exact form.
    ///
    /// The receiver is unchanged. Counting the evaluation on a ledger is the pipeline's business.
    ///
    /// # Errors
    ///
    /// As the two operations it composes.
    pub fn predict(
        &self,
        node: usize,
        factor: CjFactor<R>,
        instrument: &CausalTensor<Complex<R>>,
    ) -> Result<R, QuantumError> {
        self.intervene_mechanism(node, factor)?.evaluate(instrument)
    }

    /// The boundary warrant for tracing every leg past the first `kept_legs` out of the joint
    /// operator, with `z` the operator on the kept legs whose commutation is to survive.
    ///
    /// `z` is passed to `partial_trace_preservation_boundary`, which constructs `Z ⊗ 1_B` itself,
    /// so the theorem's shape hypothesis holds by construction. This is the typed form of what
    /// [`marginalise`](Self::marginalise) decides on.
    ///
    /// # Errors
    ///
    /// The errors of [`joint_operator`](Self::joint_operator), and the boundary function's shape
    /// errors, including `kept_legs` of zero or at least the leg count.
    pub fn boundary_warrant(
        &self,
        kept_legs: usize,
        z: &CausalTensor<Complex<R>>,
        tolerance: R,
    ) -> Result<BoundaryWarrant<R>, QuantumError> {
        let (joint, dims) = self.split(kept_legs)?;
        partial_trace_preservation_boundary(z, &joint, dims, tolerance)
    }

    /// Marginalise the factorization onto its first `kept_legs` legs, gated on the boundary
    /// warrant. Refuses when the warrant does not hold, before any call to `partial_trace`.
    ///
    /// A held warrant travels with the result, degraded by its amplification: the traced
    /// commutator is bounded by `√(d_B) · residual`, and a prior certificate's worst margin is
    /// reported times that factor, while the certificate itself is not carried.
    ///
    /// # Errors
    ///
    /// [`QuantumError::BoundaryNotHeld`] carrying the residual, the tolerance and the
    /// amplification when the warrant fails; otherwise as
    /// [`boundary_warrant`](Self::boundary_warrant).
    pub fn marginalise(
        &self,
        kept_legs: usize,
        z: &CausalTensor<Complex<R>>,
        tolerance: R,
    ) -> Result<Marginalised<R>, QuantumError> {
        let (joint, dims) = self.split(kept_legs)?;
        let warrant = partial_trace_preservation_boundary(z, &joint, dims, tolerance)?;
        if !warrant.holds {
            return Err(QuantumError::BoundaryNotHeld(format!(
                "‖[Z ⊗ 1_B, σ]‖_F = {:?} exceeds the tolerance {:?}; the traced commutator could \
                 only be bounded by {:?} × that residual, and nothing was traced",
                warrant.hypothesis_residual, warrant.tolerance, warrant.amplification
            )));
        }
        let operator = partial_trace(&joint, &dims, &[1])?;
        let prior_margin_degraded = self
            .certificate()
            .and_then(|c| c.worst_margin())
            .map(|m| m * warrant.amplification);
        Ok(Marginalised {
            operator,
            warrant,
            prior_margin_degraded,
        })
    }

    /// The joint operator and its `[d_kept, d_traced]` split at the first `kept_legs` legs.
    fn split(
        &self,
        kept_legs: usize,
    ) -> Result<(CausalTensor<Complex<R>>, [usize; 2]), QuantumError> {
        let legs = self.legs()?;
        if kept_legs == 0 || kept_legs >= legs.len() {
            return Err(QuantumError::PartialTraceShape(format!(
                "cannot keep {} of {} legs: a marginalisation keeps at least one and traces at \
                 least one",
                kept_legs,
                legs.len()
            )));
        }
        let dims: Vec<usize> = legs.values().copied().collect();
        let d_kept = dims[..kept_legs]
            .iter()
            .try_fold(1usize, |a, &d| a.checked_mul(d))
            .ok_or_else(|| {
                QuantumError::DimensionMismatch("kept leg dimensions overflow usize".into())
            })?;
        let d_traced = dims[kept_legs..]
            .iter()
            .try_fold(1usize, |a, &d| a.checked_mul(d))
            .ok_or_else(|| {
                QuantumError::DimensionMismatch("traced leg dimensions overflow usize".into())
            })?;
        Ok((self.joint_operator()?, [d_kept, d_traced]))
    }

    /// The composite of two structural candidates over disjoint node keys.
    ///
    /// The factor stores and support registries are unioned; a leg both registries name must
    /// carry one dimension and one output half, and each leg keeps the output half its part
    /// declared. A certificate is inherited only when both parts are certified and
    /// their leg sets are disjoint. Each part's certificate covers the pairs inside that part, and
    /// on disjoint legs every cross pair commutes by construction, so the parts' reports folded
    /// and marked `Inherited` certify the composite. Parts that share a leg leave the cross pair
    /// unverified whatever their arity: the composite carries no certificate, and a stage that
    /// needs one runs [`check_markov`](Self::check_markov) on the composite.
    ///
    /// # Errors
    ///
    /// [`QuantumError::CalculationError`] if either is a mechanism candidate or the node keys
    /// overlap; [`QuantumError::DimensionMismatch`] if the two registries register a leg at
    /// different dimensions or output halves, or the union fails validation.
    pub fn compose(&self, other: &Self) -> Result<Self, QuantumError> {
        let (fa, sa) = self.structural_parts()?;
        let (fb, sb) = other.structural_parts()?;
        let mut factors = ProcessFactors::new();
        let mut supports = FactorSupports::new();
        for (store, registry) in [(fa, sa), (fb, sb)] {
            for node in store.nodes() {
                if factors.get(node).is_some() {
                    return Err(QuantumError::CalculationError(format!(
                        "cannot compose: both hypotheses carry a factor at node {node}"
                    )));
                }
                factors.insert(node, store.get(node).expect("node from nodes()").clone());
                let legs = registry.support(node).expect("validated at construction");
                for &leg in legs {
                    let dim = registry.leg_dim(leg);
                    let output = registry.leg_output_dim(leg);
                    if let Some(known) = supports.declared_leg_dim(leg) {
                        if known != dim {
                            return Err(QuantumError::DimensionMismatch(format!(
                                "cannot compose: leg {leg} has dimension {known} in one part and {dim} in the other"
                            )));
                        }
                        let known_output = supports.leg_output_dim(leg);
                        if known_output != output {
                            return Err(QuantumError::DimensionMismatch(format!(
                                "cannot compose: leg {leg} has an output half of dimension \
                                 {known_output} in one part and {output} in the other"
                            )));
                        }
                    }
                    supports.set_leg_dim(leg, dim);
                    if output != 1 {
                        supports.set_leg_output_dim(leg, output);
                    }
                }
                supports.declare(node, legs);
            }
        }
        supports.validate(&factors)?;
        let certificate = match (self.certificate(), other.certificate()) {
            (Some(a), Some(b)) if a.accepted() && b.accepted() => {
                let (legs_a, _) = union_space(fa, sa)?;
                let (legs_b, _) = union_space(fb, sb)?;
                legs_a.is_disjoint(&legs_b).then(|| {
                    a.clone()
                        .fold(b.clone())
                        .with_factorization(Factorization::Inherited)
                })
            }
            _ => None,
        };
        Ok(Self {
            name: format!("{}∘{}", self.name, other.name),
            candidate: Candidate::Structural {
                factors,
                supports,
                certificate,
            },
        })
    }
}

/// The ascending legs of `node`'s declared support. A structural candidate's every factor node has
/// one, which `FactorSupports::validate` checked at construction.
fn node_legs(supports: &FactorSupports, node: usize) -> BTreeSet<usize> {
    supports
        .support(node)
        .expect("validated at construction")
        .iter()
        .copied()
        .collect()
}

/// `ρ − (Tr_out ρ / d_out) ⊗ 1_out` for a factor on legs of dimensions `dims`, where the leg at
/// position `own` pairs an input with an output half of dimension `d_out`, the input outer: the
/// factor's part that is not the identity on that output half. `output` is `d_out` in `R`, and
/// `d_out` divides the leg's dimension, as `FactorSupports::validate` checked.
fn output_half_defect<R: RealField>(
    factor: &CjFactor<R>,
    dims: &[usize],
    own: usize,
    d_out: usize,
    output: R,
) -> Result<CausalTensor<Complex<R>>, QuantumError> {
    let mut halves = dims.to_vec();
    halves[own] /= d_out;
    halves.insert(own + 1, d_out);
    let reduced = partial_trace(factor, &halves, &[own + 1])?;
    let space: BTreeMap<usize, usize> = halves.iter().copied().enumerate().collect();
    let kept: BTreeSet<usize> = (0..halves.len()).filter(|&k| k != own + 1).collect();
    let averaged =
        embed_on_legs(&reduced, &kept, &space)? * Complex::new(R::one() / output, R::zero());
    Ok(factor.clone() - averaged)
}

/// The union of the supports of every factor, and its leg-to-dimension map.
fn union_space<R: RealField>(
    factors: &ProcessFactors<R>,
    supports: &FactorSupports,
) -> Result<(BTreeSet<usize>, BTreeMap<usize, usize>), QuantumError> {
    let mut union = BTreeSet::new();
    for node in factors.nodes() {
        let legs = supports.support(node).ok_or_else(|| {
            QuantumError::DimensionMismatch(format!(
                "node {node} has a factor but no declared support"
            ))
        })?;
        union.extend(legs.iter().copied());
    }
    let space = supports.space_map(&union);
    Ok((union, space))
}

/// The decomposability report for a discovered structure: `check_c3_exclusion`, then one whole
/// check at zero over the `C(m, 3) · C(n, 3)` blocks the search ranged over.
fn decomposability_report<R: RealField>(
    structure: &CausalStructure,
) -> Result<CheckReport<R>, QuantumError> {
    structure.check_c3_exclusion()?;
    let blocks = choose3(structure.inputs().len()) * choose3(structure.outputs().len());
    let check = Check::new(CheckItem::Whole, R::zero(), R::zero());
    Ok(CheckReport::new(vec![check], blocks))
}

/// `C(n, 3)`, the number of three-element subsets, as the block count a `C₃` search ranges over.
fn choose3(n: usize) -> usize {
    if n < 3 { 0 } else { n * (n - 1) * (n - 2) / 6 }
}
