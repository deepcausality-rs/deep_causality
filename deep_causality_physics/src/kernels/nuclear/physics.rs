/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::constants::universal::speed_of_light;
use crate::real_from_f64;
use crate::{AmountOfSubstance, Energy, HalfLife, Mass, PhysicsError, Time};
use deep_causality_algebra::RealField;
use deep_causality_num::FromPrimitive;

// Kernels

/// Calculates the remaining amount of a radioactive substance: $N(t) = N_0 \cdot 2^{-t / t_{1/2}}$.
///
/// This kernel models the exponential decay of a quantity over time based on its half-life.
/// The decay follows the standard determining equation:
/// $$ N(t) = N_0 e^{-\lambda t} $$
/// where $\lambda = \frac{\ln(2)}{t_{1/2}}$.
///
/// # Arguments
/// * `n0` - Initial amount of substance $N_0$ (moles, particles, or activity).
/// * `half_life` - The time $t_{1/2}$ required for the quantity to reduce to half its initial value.
/// * `time` - The elapsed time interval $t$.
///
/// # Returns
/// * `Ok(AmountOfSubstance)` - The remaining amount of substance $N(t)$.
///
/// # Errors
/// * `Singularity` - If `half_life` is zero (infinite decay rate).
/// * `NumericalInstability` - If the remaining amount is not finite.
///
/// # References
/// * Ling, S. J., Sanny, J., and Moebs, W., "University Physics," Vol. 3, OpenStax (2016),
///   Eqs. 10.11, 10.12 and 10.15.
pub fn radioactive_decay_kernel<R>(
    n0: &AmountOfSubstance<R>,
    half_life: &HalfLife<R>,
    time: &Time<R>,
) -> Result<AmountOfSubstance<R>, PhysicsError>
where
    R: RealField + FromPrimitive,
{
    let zero = R::zero();
    if half_life.value() == zero {
        return Err(PhysicsError::Singularity(
            "Radioactive half-life cannot be zero".into(),
        ));
    }

    let two = real_from_f64::<R>(2.0);

    let decay_ratio = time.value() / half_life.value();
    let remaining = n0.value() * two.powf(-decay_ratio);

    if !remaining.is_finite() {
        return Err(PhysicsError::NumericalInstability(
            "Non-finite remaining amount in radioactive decay".into(),
        ));
    }
    AmountOfSubstance::new(remaining)
}

/// Calculates nuclear binding energy (mass defect): $E = \Delta m c^2$.
///
/// # Arguments
/// * `mass_defect` - Mass difference $\Delta m$.
///
/// # Returns
/// * `Ok(Energy)` - Binding energy $E$.
///
/// # Errors
/// * `NumericalInstability` - If the energy is not finite.
///
/// # References
/// * Ling, S. J., Sanny, J., and Moebs, W., "University Physics," Vol. 3, OpenStax (2016),
///   Eq. 10.5.
pub fn binding_energy_kernel<R>(mass_defect: &Mass<R>) -> Result<Energy<R>, PhysicsError>
where
    R: RealField + FromPrimitive,
{
    let c = speed_of_light::<R>();
    let e = mass_defect.value() * c * c;
    if !e.is_finite() {
        return Err(PhysicsError::NumericalInstability(
            "Non-finite binding energy".into(),
        ));
    }
    Energy::new(e)
}
