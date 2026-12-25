/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Lund string fragmentation kernel.

use crate::kernels::nuclear::pdg::pdg_mass;
use crate::real_from_f64;
use crate::{FourMomentum, Hadron, LundParameters, PhysicsError};

use super::kinematics::StringFrame;
use super::string::LundString;

use deep_causality_algebra::RealField;
use deep_causality_num::FromPrimitive;
use deep_causality_rand::Rng;

/// Cap on the fragmentation attempts per string.
const MAX_ATTEMPTS: usize = 100_000;

/// Lund string fragmentation kernel.
///
/// Fragments each input string, a u quark and a ū antiquark joined by a color flux tube, into
/// pseudoscalar and vector mesons of the flavors u, d and s.
///
/// # Physical Model
///
/// Each string fragments in its rest frame, with the z-axis along the quark:
///
/// 1. A new q-q̄ pair breaks the string. Its flavor has the weights u : d : s = 1 : 1 : s/u, its
///    quark and antiquark carry opposite Gaussian transverse momenta.
/// 2. A meson forms at one end of the string, chosen at random. It takes the lightcone momentum
///    fraction z, drawn from the Lund function, and the mass-shell condition p⁺ p⁻ = m² + pT²
///    fixes its other lightcone momentum.
/// 3. The rest of the string keeps the remaining lightcone momenta and the transverse recoil.
///    Steps 1 and 2 repeat while its invariant mass exceeds `min_invariant_mass`.
/// 4. If the rest would fall to that mass or below, the string decays into two mesons instead.
///    If it is too light for the two mesons drawn, the fragmentation of the string starts again.
///
/// The hadron momenta are then rotated and boosted back into the frame of the endpoints.
///
/// The kernel does not use `kappa` and `diquark_suppression`: the Lund function depends on `a`
/// and `b`, and no baryons are produced. Resonances do not decay, no parton shower precedes the
/// string, and η and η′ have no extra suppression, so the multiplicity and the particle rates are
/// not those measured in e⁺e⁻ annihilation.
///
/// The share of attempts that start again grows as `min_invariant_mass` falls, from about 1 % at
/// 2 GeV to about 80 % at 0.5 GeV. The accepted strings then hold fewer vector mesons than
/// `vector_meson_fraction` states, about 0.47 instead of 0.5 at 100 GeV with the default values.
///
/// # Conservation Laws
///
/// For each string:
///
/// - The hadron 4-momenta sum to the endpoint 4-momenta up to a rounding error of a few ε times
///   the total energy, with ε the machine epsilon of `R`.
/// - Each hadron has positive energy and lies on its mass shell up to rounding.
/// - The electric charge, the strangeness and the baryon number of the hadrons sum to zero, the
///   values of the u-ū string.
///
/// # Arguments
///
/// * `string_endpoints` - (quark, antiquark) 4-momentum pairs in GeV, in any frame
/// * `params` - Lund fragmentation parameters
/// * `rng` - Random number generator
///
/// # Returns
///
/// The hadrons of all strings, string by string, with 4-momenta in the frame of the endpoints
///
/// # Errors
///
/// * `PhysicalInvariantBroken` - A string mass that does not exceed two π⁰ masses, an endpoint
///   without positive energy or with a spacelike momentum, ends at rest relative to each other,
///   or a parameter outside its range: `lund_a`, `sigma_pt`, `strange_suppression` and
///   `min_invariant_mass` are finite and not negative, `lund_b` is finite and positive,
///   `vector_meson_fraction` lies in [0, 1].
/// * `NumericalInstability` - A non-finite endpoint momentum, or a string mass that the rounding
///   of the total energy hides.
/// * `NotConverged` - No allowed set of hadrons within the cap on the attempts, or no momentum
///   fraction within the cap on the draws. Strings within a few MeV of the lower mass limit and
///   extreme parameters reach the caps.
///
/// # Example
///
/// ```
/// # #[cfg(feature = "os-random")] {
/// use deep_causality_physics::{
///     FourMomentum, LundParameters, lund_string_fragmentation_kernel,
/// };
/// use deep_causality_rand::Xoshiro256;
///
/// let quark = FourMomentum::<f64>::new(50.0, 0.0, 0.0, 50.0);
/// let antiquark = FourMomentum::new(50.0, 0.0, 0.0, -50.0);
/// let params = LundParameters::default();
/// let mut rng = Xoshiro256::from_seed(1);
///
/// let hadrons =
///     lund_string_fragmentation_kernel(&[(quark, antiquark)], &params, &mut rng).unwrap();
/// let energy: f64 = hadrons.iter().map(|h| h.energy()).sum();
/// assert!((energy - 100.0).abs() < 1e-9);
/// # }
/// ```
pub fn lund_string_fragmentation_kernel<R, RNG>(
    string_endpoints: &[(FourMomentum<R>, FourMomentum<R>)],
    params: &LundParameters<R>,
    rng: &mut RNG,
) -> Result<Vec<Hadron<R>>, PhysicsError>
where
    R: RealField + FromPrimitive,
    RNG: Rng,
{
    check_parameters(params)?;

    let mut all_hadrons = Vec::new();
    for (quark_p, antiquark_p) in string_endpoints {
        all_hadrons.extend(fragment_single_string(*quark_p, *antiquark_p, params, rng)?);
    }

    Ok(all_hadrons)
}

/// Refuses parameters for which the model is not defined.
fn check_parameters<R: RealField>(params: &LundParameters<R>) -> Result<(), PhysicsError> {
    let not_negative = [
        params.lund_a(),
        params.sigma_pt(),
        params.strange_suppression(),
        params.min_invariant_mass(),
    ]
    .iter()
    .all(|p| p.is_finite() && *p >= R::zero());
    let b_positive = params.lund_b().is_finite() && params.lund_b() > R::zero();
    let fraction = params.vector_meson_fraction();

    if not_negative && b_positive && fraction >= R::zero() && fraction <= R::one() {
        Ok(())
    } else {
        Err(PhysicsError::PhysicalInvariantBroken(
            "Lund parameters need finite a, sigma_pt, s/u and minimum mass >= 0, finite b > 0 \
             and a vector meson fraction in [0, 1]"
                .into(),
        ))
    }
}

/// Fragment a single string into hadrons.
fn fragment_single_string<R, RNG>(
    quark_p: FourMomentum<R>,
    antiquark_p: FourMomentum<R>,
    params: &LundParameters<R>,
    rng: &mut RNG,
) -> Result<Vec<Hadron<R>>, PhysicsError>
where
    R: RealField + FromPrimitive,
    RNG: Rng,
{
    let frame = StringFrame::new(quark_p, antiquark_p)?;
    let lightest_pair = real_from_f64::<R>(2.0 * pdg_mass(111));
    if frame.mass() <= lightest_pair {
        return Err(PhysicsError::PhysicalInvariantBroken(format!(
            "A string of mass {:?} GeV is too light for two pions",
            frame.mass().to_f64()
        )));
    }

    for _ in 0..MAX_ATTEMPTS {
        if let Some(hadrons) = LundString::new(frame.mass()).fragment(params, rng)? {
            return Ok(hadrons
                .into_iter()
                .map(|(meson, pz)| {
                    Hadron::new(meson.pdg_id, frame.lab_momentum(meson.mass, meson.pt, pz))
                })
                .collect());
        }
    }
    Err(PhysicsError::NotConverged(format!(
        "No allowed set of hadrons in {MAX_ATTEMPTS} attempts for a string of mass {:?} GeV",
        frame.mass().to_f64()
    )))
}
