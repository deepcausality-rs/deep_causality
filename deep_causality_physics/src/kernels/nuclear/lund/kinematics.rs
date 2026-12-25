/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Kinematics of Lund string fragmentation.
//!
//! A string fragments in its rest frame, with the z-axis along the quark. There the lightcone
//! momenta p⁺ = E + p_z and p⁻ = E − p_z of a hadron satisfy p⁺ p⁻ = m² + pT².

use crate::real_from_f64;
use crate::{FourMomentum, PhysicsError};
use deep_causality_algebra::{Real, RealField};
use deep_causality_num::FromPrimitive;
use deep_causality_rand::Rng;
use deep_causality_stats::RandomExt;

/// Cap on the rejection draws of [`sample_z`]. The acceptance rate falls as 1 / (b m_T²).
const MAX_Z_DRAWS: usize = 100_000;

/// The rest frame of a string, with the z-axis along the quark.
#[derive(Debug, Clone, Copy)]
pub struct StringFrame<R: RealField> {
    /// Total 4-momentum of the string in the lab frame.
    total: FourMomentum<R>,
    /// Invariant mass of the string.
    mass: R,
    /// The x-, y- and z-axis of the frame.
    axes: [[R; 3]; 3],
}

impl<R: RealField + FromPrimitive> StringFrame<R> {
    /// Creates the frame of a string from the lab momenta of its ends.
    ///
    /// # Errors
    /// * `PhysicalInvariantBroken` - An endpoint without positive energy or with a spacelike
    ///   momentum, or ends at rest relative to each other, which leave the axis undefined.
    /// * `NumericalInstability` - A non-finite momentum, or a string mass that the rounding of
    ///   the total energy hides.
    pub fn new(quark: FourMomentum<R>, antiquark: FourMomentum<R>) -> Result<Self, PhysicsError> {
        let rounding = real_from_f64::<R>(16.0) * R::epsilon();
        let total = quark + antiquark;
        let mass_squared = total.invariant_mass_squared();
        if ![quark, antiquark, total]
            .iter()
            .all(|p| p.invariant_mass_squared().is_finite())
        {
            return Err(PhysicsError::NumericalInstability(
                "String endpoints have a non-finite 4-momentum or invariant mass".into(),
            ));
        }
        for p in [quark, antiquark] {
            if p.e() <= R::zero() || p.invariant_mass_squared() < -rounding * p.e() * p.e() {
                return Err(PhysicsError::PhysicalInvariantBroken(
                    "A string endpoint needs positive energy and a momentum that is not spacelike"
                        .into(),
                ));
            }
        }
        if mass_squared <= rounding * total.e() * total.e() {
            return Err(PhysicsError::NumericalInstability(
                "The string mass is not resolved at the precision of the total energy".into(),
            ));
        }
        let mass = mass_squared.sqrt();

        let inverse = FourMomentum::new(total.e(), -total.px(), -total.py(), -total.pz());
        let q = boost(quark, inverse, mass);
        let magnitude = q.momentum_magnitude();
        if magnitude <= rounding * total.e() {
            return Err(PhysicsError::PhysicalInvariantBroken(
                "The string ends are at rest relative to each other".into(),
            ));
        }
        let axis = [q.px() / magnitude, q.py() / magnitude, q.pz() / magnitude];

        Ok(Self {
            total,
            mass,
            axes: axes_around(axis),
        })
    }

    /// Invariant mass of the string.
    pub fn mass(&self) -> R {
        self.mass
    }

    /// Lab momentum of a hadron from its mass, transverse momentum and p_z in this frame.
    pub fn lab_momentum(&self, mass: R, pt: [R; 2], pz: R) -> FourMomentum<R> {
        let [x, y, z] = self.axes;
        let [px, py, pz] = [0, 1, 2].map(|i| pt[0] * x[i] + pt[1] * y[i] + pz * z[i]);
        let rest = FourMomentum::from_mass_and_momentum(mass, px, py, pz);
        let lab = boost(rest, self.total, self.mass);
        FourMomentum::from_mass_and_momentum(mass, lab.px(), lab.py(), lab.pz())
    }
}

/// Boosts `p` from the rest frame of a system into the frame where the system has the 4-momentum
/// `total` and the invariant mass `mass`.
fn boost<R: RealField>(p: FourMomentum<R>, total: FourMomentum<R>, mass: R) -> FourMomentum<R> {
    let dot = total.px() * p.px() + total.py() * p.py() + total.pz() * p.pz();
    let e = (total.e() * p.e() + dot) / mass;
    let scale = (p.e() + e) / (total.e() + mass);
    FourMomentum::new(
        e,
        p.px() + scale * total.px(),
        p.py() + scale * total.py(),
        p.pz() + scale * total.pz(),
    )
}

/// A right-handed orthonormal basis whose third vector is the unit vector `z`.
fn axes_around<R: RealField>(z: [R; 3]) -> [[R; 3]; 3] {
    let one = R::one();
    let sign = if z[2] < R::zero() { -one } else { one };
    let a = -one / (sign + z[2]);
    let b = z[0] * z[1] * a;
    [
        [one + sign * z[0] * z[0] * a, sign * b, -sign * z[0]],
        [b, sign + z[1] * z[1] * a, -z[1]],
        z,
    ]
}

/// Draws the lightcone momentum fraction z in (0, 1) of a hadron from the Lund symmetric
/// fragmentation function
/// $$ f(z) = \frac{1}{z} (1-z)^a \exp(-b m_T^2 / z) $$
///
/// (PYTHIA 6.4 manual, Eq. 12.9). `b_mt_squared` is the product $b m_T^2$. Requires `a >= 0` and
/// `b_mt_squared > 0`.
///
/// The draw is a rejection from the uniform distribution. It compares logarithms, which stay
/// finite where the exponential underflows, and it runs at `f64`; the caller lifts the result.
///
/// # Errors
/// `NotConverged` - No draw was accepted within the cap.
pub fn sample_z<RNG: Rng>(rng: &mut RNG, a: f64, b_mt_squared: f64) -> Result<f64, PhysicsError> {
    let ln_max = ln_lund_function(lund_peak(a, b_mt_squared), a, b_mt_squared);
    for _ in 0..MAX_Z_DRAWS {
        let z = rng.random::<f64>();
        let u = rng.random::<f64>();
        if z > 0.0 && Real::ln(u) < ln_lund_function(z, a, b_mt_squared) - ln_max {
            return Ok(z);
        }
    }
    Err(PhysicsError::NotConverged(format!(
        "No momentum fraction accepted in {MAX_Z_DRAWS} draws at a = {a}, b m_T^2 = {b_mt_squared}"
    )))
}

/// A real number as the `f64` at which the random draws are taken.
pub fn to_f64<R: RealField>(x: R) -> f64 {
    x.to_f64().expect("a real field element converts to f64")
}

/// Position of the maximum of the Lund function on (0, 1]: the smaller root of
/// (1 − a) z² − (1 + c) z + c = 0 with c = b m_T².
fn lund_peak(a: f64, c: f64) -> f64 {
    let root = Real::sqrt((1.0 - c) * (1.0 - c) + 4.0 * a * c);
    2.0 * c / (1.0 + c + root)
}

/// Logarithm of the Lund function, for z in (0, 1] and c = b m_T².
fn ln_lund_function(z: f64, a: f64, c: f64) -> f64 {
    let ln_tail = if a == 0.0 { 0.0 } else { a * Real::ln(1.0 - z) };
    ln_tail - Real::ln(z) - c / z
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::PhysicsErrorEnum;
    use deep_causality_rand::Xoshiro256;

    /// The Lund function, written independently of its logarithm.
    fn lund(z: f64, a: f64, c: f64) -> f64 {
        (1.0 - z).powf(a) * (-c / z).exp() / z
    }

    /// Midpoint rule for the integral of the Lund function over [lo, hi].
    fn integral(lo: f64, hi: f64, a: f64, c: f64) -> f64 {
        let n = 4_000;
        let h = (hi - lo) / n as f64;
        (0..n)
            .map(|i| lund(lo + (i as f64 + 0.5) * h, a, c) * h)
            .sum()
    }

    #[test]
    fn test_sample_z_follows_the_lund_function() {
        // Chi-squared over 20 equal bins of [0, 1] against the integrated function. 19 degrees of
        // freedom exceed 43.8 with probability 1e-3. The values of c = b m_T² are those of a pion
        // at rest in the transverse plane, of a ρ meson and of a heavy transverse mass.
        let mut rng = Xoshiro256::from_seed(2024);
        for (a, c) in [
            (0.68, 0.0179),
            (0.68, 0.59),
            (0.68, 6.0),
            (0.0, 0.3),
            (0.0, 3.0),
            (1.0, 0.8),
            (2.5, 0.2),
        ] {
            let n = 40_000;
            let mut counts = [0_usize; 20];
            for _ in 0..n {
                let z = sample_z(&mut rng, a, c).unwrap();
                counts[(z * 20.0) as usize] += 1;
            }
            let bins: Vec<f64> = (0..20)
                .map(|i| integral(i as f64 / 20.0, (i + 1) as f64 / 20.0, a, c))
                .collect();
            let total: f64 = bins.iter().sum();
            // Neighboring bins are merged up to an expected count of 5 or more; the bins left over at
            // z = 1 join the last one.
            let mut merged = vec![(0.0, 0.0)];
            for (&count, bin) in counts.iter().zip(&bins) {
                let (observed, expected) = merged.last_mut().unwrap();
                *observed += count as f64;
                *expected += n as f64 * bin / total;
                if *expected >= 5.0 {
                    merged.push((0.0, 0.0));
                }
            }
            let (observed, expected) = merged.pop().unwrap();
            let last = merged.last_mut().unwrap();
            *last = (last.0 + observed, last.1 + expected);

            let chi_squared: f64 = merged
                .iter()
                .map(|(observed, expected)| (observed - expected).powi(2) / expected)
                .sum();
            // Wilson and Hilferty: the quantile of probability 0.999 for k degrees of freedom.
            let k = (merged.len() - 1) as f64;
            let spread = 2.0 / (9.0 * k);
            let limit = k * (1.0 - spread + 3.0902 * spread.sqrt()).powi(3);
            assert!(
                chi_squared < limit,
                "a = {a}, c = {c}: {chi_squared} for {k} degrees of freedom"
            );
        }
    }

    #[test]
    fn test_mean_z_of_a_heavy_hadron() {
        // PYTHIA 6.4 manual, Eq. 12.10: <z> ≈ 1 - (1 + a) / (b m_T²) for a large m_T.
        let mut rng = Xoshiro256::from_seed(12);
        let (a, c, n) = (0.68, 400.0, 10_000);
        let rest: f64 = (0..n)
            .map(|_| 1.0 - sample_z(&mut rng, a, c).unwrap())
            .sum();
        let ratio = rest / n as f64 * c / (1.0 + a);
        assert!((ratio - 1.0).abs() < 0.04, "{ratio}");
    }

    #[test]
    fn test_breakup_vertices_follow_the_area_law() {
        // PYTHIA 6.4 manual, Eq. 12.24: Γ' = (1 - z) (Γ + m_T² / z) from one string break to the
        // next. Eq. 12.12: P(Γ) ∝ Γ^a exp(-b Γ), a gamma distribution of mean (1 + a) / b and
        // variance (1 + a) / b².
        let mut rng = Xoshiro256::from_seed(44);
        let (a, b, n) = (0.68, 0.98, 200_000);
        let (mut gamma, mut sum, mut squares) = (0.0, 0.0, 0.0);
        for i in 0..n {
            let mt_squared = [0.02, 0.6, 1.1][i % 3];
            let z = sample_z(&mut rng, a, b * mt_squared).unwrap();
            gamma = (1.0 - z) * (gamma + mt_squared / z);
            sum += gamma;
            squares += gamma * gamma;
        }
        let mean = sum / n as f64;
        let variance = squares / n as f64 - mean * mean;
        assert!((mean * b / (1.0 + a) - 1.0).abs() < 0.03, "{mean}");
        assert!(
            (variance * b * b / (1.0 + a) - 1.0).abs() < 0.06,
            "{variance}"
        );
    }

    #[test]
    fn test_lund_peak_is_the_maximum() {
        for (a, c) in [
            (0.68, 0.0179),
            (0.68, 0.59),
            (0.68, 40.0),
            (1.0, 0.8),
            (3.0, 2.0),
            (0.0, 0.4),
        ] {
            let peak = lund_peak(a, c);
            assert!(peak > 0.0 && peak < 1.0);
            let top = ln_lund_function(peak, a, c);
            for z in [peak * 0.999, (peak * 1.001).min(1.0 - (1.0 - peak) * 0.999)] {
                assert!(ln_lund_function(z, a, c) < top, "a = {a}, c = {c}, z = {z}");
            }
            assert!((top - lund(peak, a, c).ln()).abs() < 1e-12 * top.abs().max(1.0));
        }
        // Without the (1 - z)^a factor and with c >= 1 the function rises up to z = 1.
        assert_eq!(lund_peak(0.0, 3.0), 1.0);
        assert_eq!(ln_lund_function(1.0, 0.0, 3.0), -3.0);
    }

    #[test]
    fn test_sample_z_where_the_exponential_underflows() {
        // exp(-2000) is zero at f64; the peak sits at 1 - z ≈ a / c.
        let mut rng = Xoshiro256::from_seed(8);
        let z = sample_z(&mut rng, 0.68, 2000.0).unwrap();
        assert!(z > 0.98 && z < 1.0, "z = {z}");
    }

    #[test]
    fn test_sample_z_reports_a_function_too_narrow_to_sample() {
        let mut rng = Xoshiro256::from_seed(8);
        assert!(matches!(
            sample_z(&mut rng, 0.68, 1e12).unwrap_err().0,
            PhysicsErrorEnum::NotConverged(_)
        ));
    }

    #[test]
    fn test_axes_are_a_right_handed_orthonormal_basis() {
        for z in [
            [0.0, 0.0, 1.0],
            [0.0, 0.0, -1.0],
            [0.6, 0.0, 0.8],
            [0.48, -0.64, -0.6],
            [-0.36, 0.48, 0.8],
            [0.8, 0.6, 0.0],
        ] {
            let axes: [[f64; 3]; 3] = axes_around(z);
            assert_eq!(axes[2], z);
            for i in 0..3 {
                for j in 0..3 {
                    let dot: f64 = (0..3).map(|k| axes[i][k] * axes[j][k]).sum();
                    let want = if i == j { 1.0 } else { 0.0 };
                    assert!((dot - want).abs() < 1e-14, "{z:?}: {i} {j} {dot}");
                }
            }
            let [x, y, _] = axes;
            let cross = [
                x[1] * y[2] - x[2] * y[1],
                x[2] * y[0] - x[0] * y[2],
                x[0] * y[1] - x[1] * y[0],
            ];
            for k in 0..3 {
                assert!((cross[k] - z[k]).abs() < 1e-14, "{z:?}");
            }
        }
    }

    #[test]
    fn test_frame_puts_the_quark_on_the_z_axis() {
        // The quark (50, 30, 0, 40) and an antiquark of 20 GeV along -x: s = 2 q·q̄ =
        // 2 (50 * 20 + 30 * 20) = 3200. In the rest frame a massless quark has E = p_z = √s / 2.
        let quark = FourMomentum::new(50.0, 30.0, 0.0, 40.0);
        let antiquark = FourMomentum::new(20.0, -20.0, 0.0, 0.0);
        let frame = StringFrame::<f64>::new(quark, antiquark).unwrap();
        assert!((frame.mass() - 3200.0_f64.sqrt()).abs() < 1e-12);

        let half = frame.mass() / 2.0;
        for (pz, want) in [(half, quark), (-half, antiquark)] {
            let got = frame.lab_momentum(0.0, [0.0, 0.0], pz);
            let error = got - want;
            for component in [error.e(), error.px(), error.py(), error.pz()] {
                assert!(component.abs() < 1e-12, "{got:?}, expected {want:?}");
            }
        }
    }

    #[test]
    fn test_frame_of_an_aligned_string_keeps_the_axes() {
        let quark = FourMomentum::new(5.0, 0.0, 0.0, 5.0);
        let antiquark = FourMomentum::new(5.0, 0.0, 0.0, -5.0);
        let frame = StringFrame::<f64>::new(quark, antiquark).unwrap();
        let p = frame.lab_momentum(0.5, [0.3, -0.4], 1.5);
        assert_eq!((p.px(), p.py(), p.pz()), (0.3, -0.4, 1.5));
    }

    #[test]
    fn test_boost_agrees_with_boost_z() {
        // A system of mass 4 with total (5, 0, 0, 3) moves at β = 0.6.
        let p = FourMomentum::new(3.0, 1.0, -0.5, 0.75);
        let got: FourMomentum<f64> = boost(p, FourMomentum::new(5.0, 0.0, 0.0, 3.0), 4.0);
        let want = p.boost_z(-0.6);
        assert!((got - want).e().abs() < 1e-14 && (got - want).pz().abs() < 1e-14);
        assert_eq!((got.px(), got.py()), (1.0, -0.5));
    }
}
