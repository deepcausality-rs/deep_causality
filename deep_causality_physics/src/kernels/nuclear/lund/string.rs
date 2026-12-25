/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! State of a string during fragmentation.
//!
//! The state holds the two ends of the string in its rest frame. Each hadron takes its lightcone
//! momentum, transverse momentum and flavor out of the state.

use super::flavor::{Meson, QuarkFlavor, select_meson, select_pair_pt, select_quark_flavor};
use super::kinematics::{sample_z, to_f64};
use crate::real_from_f64;
use crate::{LundParameters, PhysicsError};
use deep_causality_algebra::{Real, RealField};
use deep_causality_num::FromPrimitive;
use deep_causality_rand::Rng;

/// A hadron in the rest frame of the string: the meson and its p_z.
pub type StringHadron<R> = (Meson<R>, R);

/// An end of the string.
#[derive(Debug, Clone, Copy)]
struct StringEnd<R: RealField> {
    /// Flavor of the quark or antiquark at this end.
    flavor: QuarkFlavor,
    /// Transverse momentum of the end.
    pt: [R; 2],
    /// Lightcone momentum the string has left along the direction of this end: W⁺ at the quark
    /// end, W⁻ at the antiquark end.
    w: R,
}

/// The part of a string that has not fragmented yet: its quark end and its antiquark end.
#[derive(Debug, Clone, Copy)]
pub struct LundString<R: RealField> {
    ends: [StringEnd<R>; 2],
}

impl<R: RealField + FromPrimitive> LundString<R> {
    /// Creates a u-ū string of the given mass in its rest frame.
    pub fn new(mass: R) -> Self {
        let end = StringEnd {
            flavor: QuarkFlavor::Up,
            pt: [R::zero(); 2],
            w: mass,
        };
        Self { ends: [end; 2] }
    }

    /// Fragments the string into hadrons whose momenta sum to that of the string.
    ///
    /// Returns `None` if the last piece of string is too light for the two mesons drawn for it.
    ///
    /// # Errors
    /// `NotConverged` - The momentum fraction of a hadron could not be drawn.
    pub fn fragment<RNG: Rng>(
        mut self,
        params: &LundParameters<R>,
        rng: &mut RNG,
    ) -> Result<Option<Vec<StringHadron<R>>>, PhysicsError> {
        let min_mass_squared = params.min_invariant_mass() * params.min_invariant_mass();
        let mut hadrons = Vec::new();
        // A hadron of transverse mass m_T that takes the fraction z leaves the squared mass
        // (1 - z)(W² - m_T² / z) <= (W - m_T)². No meson is lighter than the π⁰, so a string of
        // mass W yields at most W / m_π⁰ hadrons.
        loop {
            // The new pair breaks the string. Its antiquark joins the quark end with the
            // transverse momentum kt, its quark joins the antiquark end with -kt.
            let flavor = select_quark_flavor(rng, params.strange_suppression());
            let kt = select_pair_pt(rng, params.sigma_pt());
            let kicks = [kt, [-kt[0], -kt[1]]];
            let [quark, antiquark] = self.ends;
            let mut meson = |q, qbar, end: StringEnd<R>, kick: [R; 2]| {
                let id = select_meson(rng, q, qbar, params.vector_meson_fraction());
                Meson::new(id, [end.pt[0] + kick[0], end.pt[1] + kick[1]])
            };
            let sides = [
                meson(quark.flavor, flavor, quark, kicks[0]),
                meson(flavor, antiquark.flavor, antiquark, kicks[1]),
            ];

            // One of the two mesons leaves the string, the other end stays.
            let near = usize::from(rng.random_boolean());
            let far = 1 - near;
            let mt_squared = sides[near].mt_squared();
            let b_mt_squared = to_f64(params.lund_b() * mt_squared);
            let z = real_from_f64::<R>(sample_z(rng, to_f64(params.lund_a()), b_mt_squared)?);
            let taken = lightcone_momenta(z, self.ends[near].w, mt_squared);
            let rest = [self.ends[near].w - taken[0], self.ends[far].w - taken[1]];
            if rest[0] * rest[1] - sides[far].pt_squared() <= min_mass_squared {
                return Ok(self.decay(hadrons, sides, params.lund_b(), rng));
            }

            hadrons.push((sides[near], axial_momentum(near, taken)));
            self.ends[near] = StringEnd {
                flavor,
                pt: kicks[far],
                w: rest[0],
            };
            self.ends[far].w = rest[1];
        }
    }

    /// Decays the string into the two mesons on the sides of its last break and appends them to
    /// `hadrons`. Returns `None` if the string is too light for them.
    ///
    /// The conservation laws leave two solutions: each meson moves in the direction of its end of
    /// the string, or against it. The weights exp(-b Γ) of the solutions have the ratio
    /// 1 : exp(-b √λ), where Γ is the product of p⁻ of the first and p⁺ of the second meson
    /// (PYTHIA 6.4 manual, Eq. 12.21).
    fn decay<RNG: Rng>(
        &self,
        mut hadrons: Vec<StringHadron<R>>,
        sides: [Meson<R>; 2],
        lund_b: R,
        rng: &mut RNG,
    ) -> Option<Vec<StringHadron<R>>> {
        let w_squared = self.ends[0].w * self.ends[1].w;
        let mt_squared = sides.map(|meson| meson.mt_squared());
        let [mt1, mt2] = mt_squared.map(|m| m.sqrt());
        let above_threshold = w_squared - (mt1 + mt2) * (mt1 + mt2);
        if above_threshold <= R::zero() {
            return None;
        }
        let sqrt_lambda = (above_threshold * (w_squared - (mt1 - mt2) * (mt1 - mt2))).sqrt();
        let crossed = rng.random_bool(1.0 / (1.0 + Real::exp(to_f64(lund_b * sqrt_lambda))));

        for (side, meson) in sides.into_iter().enumerate() {
            let other = 1 - side;
            let direction = if crossed { other } else { side };
            let fraction =
                half(w_squared + mt_squared[side] - mt_squared[other] + sqrt_lambda) / w_squared;
            let taken = lightcone_momenta(fraction, self.ends[direction].w, mt_squared[side]);
            hadrons.push((meson, axial_momentum(direction, taken)));
        }
        Some(hadrons)
    }
}

/// Lightcone momenta along and against the direction of an end for a hadron that takes the
/// `fraction` of the momentum `w` of that end. Their product is `mt_squared`.
fn lightcone_momenta<R: RealField>(fraction: R, w: R, mt_squared: R) -> [R; 2] {
    let along = fraction * w;
    [along, mt_squared / along]
}

/// p_z of a hadron from its lightcone momenta along and against the direction of an end: +z for
/// the quark end 0, -z for the antiquark end 1.
fn axial_momentum<R: RealField>(end: usize, [along, against]: [R; 2]) -> R {
    if end == 0 {
        half(along - against)
    } else {
        half(against - along)
    }
}

fn half<R: RealField>(x: R) -> R {
    x / (R::one() + R::one())
}

#[cfg(test)]
mod tests {
    use super::*;
    use deep_causality_rand::Xoshiro256;

    fn string(w_plus: f64, w_minus: f64) -> LundString<f64> {
        let mut string = LundString::new(w_plus);
        string.ends[1].w = w_minus;
        string
    }

    #[test]
    fn test_decay_conserves_the_lightcone_momenta_of_the_string() {
        // W+ = 5 and W- = 1.25: E = 3.125 and p_z = 1.875.
        let sides = [Meson::new(-321, [0.3, -0.1]), Meson::new(213, [-0.2, 0.4])];
        let mut rng = Xoshiro256::from_seed(1);
        let mut directions = [0, 0];
        for _ in 0..200 {
            let pair = string(5.0, 1.25)
                .decay(Vec::new(), sides, 0.1, &mut rng)
                .unwrap();
            let e: f64 = pair
                .iter()
                .map(|(meson, pz)| (meson.mt_squared() + pz * pz).sqrt())
                .sum();
            let pz: f64 = pair.iter().map(|(_, pz)| pz).sum();
            assert!((e - 3.125).abs() < 1e-13, "E = {e}");
            assert!((pz - 1.875).abs() < 1e-13, "p_z = {pz}");
            assert_eq!((pair[0].0.pdg_id, pair[1].0.pdg_id), (-321, 213));
            directions[usize::from(pair[0].1 < pair[1].1)] += 1;
        }
        // A small b leaves both solutions likely.
        assert!(directions[0] > 0 && directions[1] > 0, "{directions:?}");
    }

    #[test]
    fn test_decay_weighs_the_two_solutions_by_the_area_law() {
        // Two pions from a string of mass W: √λ = 2 W p with p² = W²/4 - m².
        let (w, b) = (0.8_f64, 1.2);
        let pion = Meson::<f64>::new(211, [0.0, 0.0]);
        let p = (w * w / 4.0 - pion.mass * pion.mass).sqrt();
        let crossed = (-b * 2.0 * w * p).exp() / (1.0 + (-b * 2.0 * w * p).exp());

        let mut rng = Xoshiro256::from_seed(17);
        let n = 40_000;
        let count = (0..n)
            .filter(|_| {
                let pair = string(w, w)
                    .decay(Vec::new(), [pion; 2], b, &mut rng)
                    .unwrap();
                assert!((pair[0].1.abs() - p).abs() < 1e-14);
                pair[0].1 < 0.0
            })
            .count();
        // Binomial standard deviation at most 0.0025.
        let frequency = count as f64 / n as f64;
        assert!(
            (frequency - crossed).abs() < 0.01,
            "{frequency}, expected {crossed}"
        );
    }

    #[test]
    fn test_decay_below_threshold_is_refused() {
        let mut rng = Xoshiro256::from_seed(1);
        // m_T = 0.5 for a π⁰ needs p_T² = 0.25 - m²; two of them need W > 1.
        let pt = (0.25 - 0.1349768_f64 * 0.1349768).sqrt();
        let sides = [Meson::new(111, [pt, 0.0]), Meson::new(111, [0.0, pt])];
        for (w, allowed) in [(0.999, false), (1.001, true)] {
            let pair = string(w, w).decay(Vec::new(), sides, 1.0, &mut rng);
            assert_eq!(pair.is_some(), allowed, "W = {w}");
        }
    }

    #[test]
    fn test_first_hadron_takes_the_lund_fraction_of_the_string() {
        // Vector mesons of u and d only, without transverse momentum: m² is 0.601 for ρ and 0.613
        // for ω. At b = 4 the mean of the Lund function varies by 0.001 between the two.
        let params = LundParameters::new(1.0, 0.68, 4.0, 0.0, 0.0, 0.1, 1.0, 3.0);
        let lund = |z: f64| (1.0 - z).powf(0.68) * (-4.0 * 0.604 / z).exp() / z;
        let grid = || (0..10_000).map(|i| (i as f64 + 0.5) / 10_000.0);
        let want = grid().map(|z| z * lund(z)).sum::<f64>() / grid().map(lund).sum::<f64>();

        let mut rng = Xoshiro256::from_seed(31);
        let (mut sum, mut count) = (0.0, 0);
        while count < 10_000 {
            let hadrons = LundString::new(1e4_f64)
                .fragment(&params, &mut rng)
                .unwrap();
            if let Some(hadrons) = hadrons {
                let (meson, pz) = hadrons[0];
                sum += (pz.abs() + (meson.mt_squared() + pz * pz).sqrt()) / 1e4;
                count += 1;
            }
        }
        // The standard deviation of z is below 0.2.
        let mean = sum / count as f64;
        assert!((mean - want).abs() < 0.01, "{mean}, expected {want}");
    }
}
