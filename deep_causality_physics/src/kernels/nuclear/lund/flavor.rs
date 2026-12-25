/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Flavor, spin and transverse momentum of the pairs that break a string.
//!
//! # Precision boundary
//!
//! Masses and transverse momenta are generic over `R: RealField`. The Monte Carlo draws are taken
//! at `f64`: a discrete choice compares the draw against a probability at `f64`, and a Gaussian
//! draw is lifted into `R` and scaled there.

use super::kinematics::to_f64;
use crate::kernels::nuclear::pdg::pdg_mass;
use crate::real_from_f64;
use deep_causality_algebra::RealField;
use deep_causality_num::FromPrimitive;
use deep_causality_rand::Rng;
use deep_causality_stats::{RandomExt, StandardNormal};

/// The quark flavors a string break creates, with their PDG quark numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuarkFlavor {
    Down = 1,
    Up = 2,
    Strange = 3,
}

/// A meson at a string break: its PDG id, its mass and its transverse momentum in GeV.
#[derive(Debug, Clone, Copy)]
pub struct Meson<R: RealField> {
    pub pdg_id: i32,
    pub mass: R,
    pub pt: [R; 2],
}

impl<R: RealField + FromPrimitive> Meson<R> {
    /// Creates a meson with the tabulated mass of `pdg_id`.
    pub fn new(pdg_id: i32, pt: [R; 2]) -> Self {
        Self {
            pdg_id,
            mass: real_from_f64(pdg_mass(pdg_id)),
            pt,
        }
    }

    /// Transverse mass squared, m² + pT².
    pub fn mt_squared(&self) -> R {
        self.mass * self.mass + self.pt_squared()
    }

    /// Transverse momentum squared.
    pub fn pt_squared(&self) -> R {
        self.pt[0] * self.pt[0] + self.pt[1] * self.pt[1]
    }
}

/// Draws the flavor of a new pair with probabilities u : d : s = 1 : 1 : `strange_suppression`.
pub fn select_quark_flavor<R, RNG>(rng: &mut RNG, strange_suppression: R) -> QuarkFlavor
where
    R: RealField + FromPrimitive,
    RNG: Rng,
{
    let two = real_from_f64::<R>(2.0);
    if rng.random_bool(to_f64(strange_suppression / (two + strange_suppression))) {
        QuarkFlavor::Strange
    } else if rng.random_boolean() {
        QuarkFlavor::Up
    } else {
        QuarkFlavor::Down
    }
}

/// Draws the PDG id of the meson that `quark` and `antiquark` form.
///
/// The meson is a vector with probability `vector_fraction` and a pseudoscalar otherwise.
pub fn select_meson<R, RNG>(
    rng: &mut RNG,
    quark: QuarkFlavor,
    antiquark: QuarkFlavor,
    vector_fraction: R,
) -> i32
where
    R: RealField,
    RNG: Rng,
{
    let is_vector = rng.random_bool(to_f64(vector_fraction));
    if quark == antiquark {
        diagonal_meson_id(quark, is_vector, rng.random::<f64>())
    } else {
        open_meson_id(quark, antiquark, is_vector)
    }
}

/// PDG id of a meson of two different flavors.
///
/// The id is `100 q_heavy + 10 q_light + 2J + 1`. It is positive when the heavier flavor is an
/// up-type quark or a down-type antiquark, so that π⁺ (u d̄), K⁺ (u s̄) and K⁰ (d s̄) are positive.
fn open_meson_id(quark: QuarkFlavor, antiquark: QuarkFlavor, is_vector: bool) -> i32 {
    let (q, qbar) = (quark as i32, antiquark as i32);
    let id = 100 * q.max(qbar) + 10 * q.min(qbar) + if is_vector { 3 } else { 1 };
    let heavy_is_up_type = q.max(qbar) == QuarkFlavor::Up as i32;
    if heavy_is_up_type == (q > qbar) {
        id
    } else {
        -id
    }
}

/// PDG id of a flavor-diagonal meson, selected by `u` in `[0, 1)`.
///
/// | pair   | pseudoscalar             | vector         |
/// |--------|--------------------------|----------------|
/// | uū, dd̄ | π⁰ 1/2, η 1/4, η′ 1/4    | ρ⁰ 1/2, ω 1/2  |
/// | ss̄     | η 1/2, η′ 1/2            | φ              |
///
/// The ids are positive: each of these mesons is its own antiparticle. The weights are the squared
/// amplitudes of Eq. 12.2 of the PYTHIA 6.4 manual, without its extra suppression of η and η′.
fn diagonal_meson_id(flavor: QuarkFlavor, is_vector: bool, u: f64) -> i32 {
    match (flavor == QuarkFlavor::Strange, is_vector) {
        (true, true) => 333,
        (true, false) if u < 0.5 => 221,
        (true, false) => 331,
        (false, true) if u < 0.5 => 113,
        (false, true) => 223,
        (false, false) if u < 0.5 => 111,
        (false, false) if u < 0.75 => 221,
        (false, false) => 331,
    }
}

/// Draws the transverse momentum of the antiquark of a new pair; the quark carries the opposite.
///
/// Each component is Gaussian with standard deviation `sigma / √2`. A meson between two breaks
/// sums the contributions of both, which gives each of its components the width `sigma`
/// (PYTHIA 6.4 manual, Sec. 12.1.1).
pub fn select_pair_pt<R, RNG>(rng: &mut RNG, sigma: R) -> [R; 2]
where
    R: RealField + FromPrimitive,
    RNG: Rng,
{
    let width = sigma / real_from_f64::<R>(2.0).sqrt();
    [(); 2].map(|_| width * real_from_f64::<R>(rng.sample(StandardNormal)))
}

#[cfg(test)]
mod tests {
    use super::QuarkFlavor::{Down, Strange, Up};
    use super::*;
    use crate::pdg_lookup;
    use deep_causality_num::BFloat16;
    use deep_causality_rand::Xoshiro256;

    #[test]
    fn test_open_meson_ids_follow_the_pdg_scheme() {
        // PDG quark contents: π⁺ = u d̄, K⁺ = u s̄, K⁰ = d s̄.
        for (q, qbar, id) in [(Up, Down, 211), (Up, Strange, 321), (Down, Strange, 311)] {
            assert_eq!(open_meson_id(q, qbar, false), id);
            assert_eq!(open_meson_id(qbar, q, false), -id);
            assert_eq!(open_meson_id(q, qbar, true), id + 2);
            assert_eq!(open_meson_id(qbar, q, true), -id - 2);
        }
    }

    #[test]
    fn test_meson_charge_is_the_sum_of_the_quark_charges() {
        let thirds = |q: QuarkFlavor| if q == Up { 2.0 } else { -1.0 };
        for q in [Up, Down, Strange] {
            for qbar in [Up, Down, Strange] {
                for is_vector in [false, true] {
                    let ids = if q == qbar {
                        [0.1, 0.6, 0.9].map(|u| diagonal_meson_id(q, is_vector, u))
                    } else {
                        [open_meson_id(q, qbar, is_vector); 3]
                    };
                    for id in ids {
                        let data = pdg_lookup(id).unwrap();
                        assert_eq!(data.charge(), (thirds(q) - thirds(qbar)) / 3.0, "{id}");
                        assert_eq!(data.spin(), if is_vector { 1.0 } else { 0.0 }, "{id}");
                    }
                }
            }
        }
    }

    #[test]
    fn test_diagonal_mesons_mix() {
        for q in [Up, Down] {
            let ids = [0.0, 0.49, 0.5, 0.74, 0.75, 0.99].map(|u| diagonal_meson_id(q, false, u));
            assert_eq!(ids, [111, 111, 221, 221, 331, 331]);
            assert_eq!(
                [0.49, 0.5].map(|u| diagonal_meson_id(q, true, u)),
                [113, 223]
            );
        }
        assert_eq!(
            [0.49, 0.5].map(|u| diagonal_meson_id(Strange, false, u)),
            [221, 331]
        );
        assert_eq!(
            [0.0, 0.99].map(|u| diagonal_meson_id(Strange, true, u)),
            [333, 333]
        );
    }

    #[test]
    fn test_flavor_and_spin_frequencies() {
        // Binomial standard deviation of a frequency over 40 000 draws: at most 0.0025.
        let mut rng = Xoshiro256::from_seed(11);
        let n = 40_000;
        let (mut up, mut strange, mut vector) = (0, 0, 0);
        for _ in 0..n {
            match select_quark_flavor(&mut rng, 0.3_f64) {
                Up => up += 1,
                Strange => strange += 1,
                Down => {}
            }
            vector += (select_meson(&mut rng, Up, Down, 0.7_f64) == 213) as i32;
        }
        let frequency = |count: i32| count as f64 / n as f64;
        assert!((frequency(up) - 1.0 / 2.3).abs() < 0.01);
        assert!((frequency(strange) - 0.3 / 2.3).abs() < 0.01);
        assert!((frequency(vector) - 0.7).abs() < 0.01);
    }

    #[test]
    fn test_certain_and_impossible_choices_are_exact_at_a_narrow_scalar() {
        let mut rng = Xoshiro256::from_seed(5);
        let r = real_from_f64::<BFloat16>;
        for _ in 0..20_000 {
            assert_ne!(select_quark_flavor(&mut rng, r(0.0)), Strange);
            assert_eq!(select_meson(&mut rng, Up, Down, r(1.0)), 213);
            assert_eq!(select_meson(&mut rng, Up, Down, r(0.0)), 211);
        }
    }

    #[test]
    fn test_pair_pt_moments() {
        // Var(p_x) = Var(p_y) = σ²/2 = 0.32 at σ = 0.8, and the components are independent.
        // The standard error of the variance over 40 000 draws is 0.32 √(2/40000) = 0.0023.
        let mut rng = Xoshiro256::from_seed(3);
        let n = 40_000;
        let (mut xx, mut yy, mut xy, mut x) = (0.0, 0.0, 0.0, 0.0);
        for _ in 0..n {
            let [px, py]: [f64; 2] = select_pair_pt(&mut rng, 0.8);
            xx += px * px;
            yy += py * py;
            xy += px * py;
            x += px;
        }
        let mean = |sum: f64| sum / n as f64;
        assert!((mean(xx) - 0.32).abs() < 0.01);
        assert!((mean(yy) - 0.32).abs() < 0.01);
        assert!(mean(xy).abs() < 0.01);
        assert!(mean(x).abs() < 0.015);
    }

    #[test]
    fn test_transverse_mass() {
        let kaon = Meson::<f64>::new(-321, [0.3, -0.4]);
        assert_eq!(kaon.mass, 0.493677);
        assert!((kaon.pt_squared() - 0.25).abs() < 1e-15);
        assert!((kaon.mt_squared() - (0.493677 * 0.493677 + 0.25)).abs() < 1e-15);
    }
}
