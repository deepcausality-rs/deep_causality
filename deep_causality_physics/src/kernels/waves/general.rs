/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! # Wave Mechanics
//!
//! This module implements core wave mechanics kernels, focusing on classical wave propagation
//! and Doppler effects. The implementation prioritizes type safety and physical correctness,
//! ensuring that operations respect domain limits (e.g., sonic singularities).
//!
//! # References
//! * Ling, S. J., Sanny, J., & Moebs, W., "University Physics, Volume 1," OpenStax (2016), Sec. 17.7
//!   (Doppler effect, Eqs. 17.18–17.20).
//! * Halliday, D., Resnick, R., & Walker, J., "Fundamentals of Physics," 8th ed., Wiley (2007)
//!   (wave speed).
use crate::kernels::fluids::dimensionless::ensure_nonzero;
use crate::{Frequency, Length, PhysicsError, Speed};
use deep_causality_algebra::RealField;

/// Calculates the speed of a wave given its frequency and wavelength: $v = f \lambda$.
///
/// # Errors
/// `NumericalInstability` if the product overflows.
pub fn wave_speed_kernel<R>(
    frequency: &Frequency<R>,
    wavelength: &Length<R>,
) -> Result<Speed<R>, PhysicsError>
where
    R: RealField,
{
    let v = frequency.value() * wavelength.value();

    if v.is_infinite() {
        return Err(PhysicsError::NumericalInstability(
            "Wave speed calculation resulted in infinity".into(),
        ));
    }

    Speed::new(v)
}

/// Calculates the observed frequency due to the Doppler effect for longitudinal motion.
///
/// Formula: $f_{obs} = f_{src} \frac{v + v_o}{v - v_s}$
///
/// $v_o$ is the speed of the observer toward the source and $v_s$ that of the source toward the
/// observer, both relative to the medium.
///
/// # Errors
/// * `MetricSingularity` if $v - v_s \le \sqrt{\epsilon} v$, $\epsilon$ the machine epsilon of `R`.
/// * `PhysicalInvariantBroken` if $v - v_s$ or the observed frequency is not finite.
pub fn doppler_effect_kernel<R>(
    freq_source: &Frequency<R>,
    wave_speed: &Speed<R>,
    obs_speed: &Speed<R>,
    src_speed: &Speed<R>,
) -> Result<Frequency<R>, PhysicsError>
where
    R: RealField,
{
    let v = wave_speed.value();
    let vo = obs_speed.value();
    let vs = src_speed.value();

    let denominator = v - vs;

    // Precision-aware, scale-relative sonic-singularity check:
    // scale the tolerance by |wave_speed| so the test is meaningful at any
    // precision (f32, f64, Float106) and at any wave-speed magnitude (sound,
    // light, ...). `sqrt(R::epsilon())` is the standard relative-tolerance
    // choice for first-order conditions in floating-point arithmetic.
    let eps = R::epsilon().sqrt() * v.abs();
    if denominator <= eps {
        return Err(PhysicsError::MetricSingularity(
            "Source speed equals or exceeds wave speed - Sonic Singularity".into(),
        ));
    }

    let denominator = ensure_nonzero(denominator, "doppler_effect_kernel: v - v_s")?;
    let f_obs = freq_source.value() * ((v + vo) / denominator);

    Frequency::new(f_obs)
}
