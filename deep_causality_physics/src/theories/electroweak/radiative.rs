/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use crate::PhysicsError;
use crate::constants::FERMI_CONSTANT;
use crate::kernels::finite::require_finite;
use deep_causality_algebra::RealField;
use deep_causality_num::{FromPrimitive, lift};
use std::f64::consts::PI;

/// Container for computed radiative corrections
#[derive(Debug, Clone, Copy, Default)]
pub struct RadiativeCorrections<T> {
    /// Veltman screening correction (Δρ) from top/bottom mass splitting
    pub delta_rho: T,
    /// Standard Radiative Correction Factor (Δr) referenced to α(0)
    pub delta_r: T,
    /// Loop-corrected W boson mass
    pub w_mass_corrected: T,
    /// Effective Sin²θ_W (for Z-pole decay widths)
    pub sin2_theta_eff: T,
}

/// Calculates the Veltman screening correction (Δρ)
///
/// This correction arises from the large mass splitting between the top and bottom quarks
/// in vacuum polarization loops. It is the dominant contribution to the ρ parameter deviation.
///
/// # Formula
/// ```text
/// Δρ = (3 · G_F · m_t²) / (8 · π² · √2)
/// ```
///
/// # References
/// * Navas, S., et al. (Particle Data Group), "Review of Particle Physics," Phys. Rev. D 110, 030001
///   (2024), Sec. 10, Eq. (10.23), where it is `ρ_t`.
pub fn calculate_delta_rho<T>(top_mass: T) -> T
where
    T: RealField + FromPrimitive,
{
    let gf = lift::<T>(FERMI_CONSTANT);
    let pi = lift::<T>(PI);
    let sqrt2 = lift::<T>(2.0).sqrt();

    let numerator = lift::<T>(3.0) * gf * top_mass * top_mass;
    let denominator = lift::<T>(8.0) * pi * pi * sqrt2;
    numerator / denominator
}

/// Calculates the Weak part of the radiative correction (Δr_weak)
///
/// When using α(M_Z), the large QED running (Δα) is absorbed.
/// The remaining correction is dominated by Veltman screening.
///
/// # Formula
/// ```text
/// Δr_weak ≈ - (cos²θ_W / sin²θ_W) · Δρ
/// ```
///
/// # References
/// * Navas, S., et al. (Particle Data Group), "Review of Particle Physics," Phys. Rev. D 110, 030001
///   (2024), Sec. 10.2.4: `Δr ∼ Δr₀ - ρ_t / tan²θ_W`.
pub fn calculate_delta_r_weak<T>(sin2_theta_w: T, delta_rho: T) -> T
where
    T: RealField + FromPrimitive,
{
    let one = lift::<T>(1.0);
    let cos2_theta_w = one - sin2_theta_w;
    let cot2_theta_w = cos2_theta_w / sin2_theta_w;
    -cot2_theta_w * delta_rho
}

/// Calculates the Effective Weak Mixing Angle
///
/// Used for Z-pole asymmetries and partial widths.
///
/// # Formula
/// ```text
/// sin²θ_eff ≈ sin²θ_W + cos²θ_W · Δρ
/// ```
///
/// # References
/// * Navas, S., et al. (Particle Data Group), "Review of Particle Physics," Phys. Rev. D 110, 030001
///   (2024), Sec. 10, Eq. (10.25): `ŝ_Z² = c s_W²` with
///   the top-mass dependence `c ∼ 1 + ρ_t / tan²θ_W`.
pub fn calculate_effective_angle<T>(sin2_theta_w: T, delta_rho: T) -> T
where
    T: RealField + FromPrimitive,
{
    let one = lift::<T>(1.0);
    let cos2 = one - sin2_theta_w;
    sin2_theta_w + cos2 * delta_rho
}

/// Iteratively solves for the physical W boson mass using High-Energy Inputs.
///
/// USAGE NOTE: This function takes α(M_Z) as the primary coupling input to ensure
/// high precision in the mass calculation, avoiding errors from manual Δα reconstruction.
///
/// The Solver Equation (renormalized to M_Z scale):
/// ```text
/// M_W² (1 - M_W²/M_Z²) = (π · α(M_Z)) / (√2 · G_F · (1 - Δr_weak))
/// ```
///
/// Returns a `RadiativeCorrections` struct containing the *Standard* Δr (referenced to α(0))
/// for consistency with standard reporting.
///
/// The iteration starts at 80.30 GeV and stops when a step is below 1e-6 GeV, or below 4 units of
/// rounding of `M_W` where the scalar type cannot resolve that.
///
/// # Errors
/// * [`PhysicsError::NumericalInstability`] if an input or a correction is not finite, or the
///   equation has no real solution for the inputs.
/// * [`PhysicsError::PhysicalInvariantBroken`] if the Z mass or a coupling is not positive, or the
///   top mass is negative.
/// * [`PhysicsError::NotConverged`] if 20 iterations do not reach the target accuracy.
///
/// # References
/// * Navas, S., et al. (Particle Data Group), "Review of Particle Physics," Phys. Rev. D 110, 030001
///   (2024), Sec. 10, Eqs. (10.22a) and (10.22b).
pub fn solve_w_mass<T>(
    mz: T,
    top_mass: T,
    alpha_mz: T,
    alpha_0: T, // Used only for reporting Standard Delta R
    g_f: T,
) -> Result<RadiativeCorrections<T>, PhysicsError>
where
    T: RealField + FromPrimitive,
{
    // An infinite `g_f` would converge to `M_Z`, and `alpha_0` does not enter the iteration.
    require_finite(
        &[mz, top_mass, alpha_mz, alpha_0, g_f],
        "Non-finite input in the W mass iteration",
    )?;
    // The iteration uses squares, so it would accept a mass of either sign.
    let zero = T::zero();
    if top_mass < zero || [mz, alpha_mz, alpha_0, g_f].iter().any(|&x| x <= zero) {
        return Err(PhysicsError::PhysicalInvariantBroken(
            "The Z mass and the couplings must be positive, the top mass non-negative".into(),
        ));
    }

    // 1. Calculate Δρ (depends only on m_t, G_F)
    let delta_rho = calculate_delta_rho(top_mass);

    // 2. Initial guess
    let mut mw = lift::<T>(80.30);
    let max_iters = 20;

    let mut delta_r_weak = lift::<T>(0.0);
    let mut sin2_eff = lift::<T>(0.0);
    let mut converged = false;
    // let mut sin2_on_shell; // Removed unused variable warning if detected, but it's used in loop.

    for _ in 0..max_iters {
        // Calculate On-Shell sin²θ_W from current M_W
        let sin2_on_shell = lift::<T>(1.0) - (mw * mw) / (mz * mz);

        // Update Weak Correction (Δr_weak)
        delta_r_weak = calculate_delta_r_weak(sin2_on_shell, delta_rho);

        // Update Effective Angle for report
        sin2_eff = calculate_effective_angle(sin2_on_shell, delta_rho);

        // Calculate RHS constant A using ALPHA_MZ
        // A = (π · α(M_Z)) / (√2 · G_F · (1 - Δr_weak))
        let pi = lift::<T>(PI);
        let sqrt2 = lift::<T>(2.0).sqrt();

        let numerator = pi * alpha_mz;
        let denominator = sqrt2 * g_f * (lift::<T>(1.0) - delta_r_weak);
        let a = numerator / denominator;

        // Solve Quadratic for M_W^2
        let mz2 = mz * mz;
        let discriminant = mz2 * mz2 - lift::<T>(4.0) * mz2 * a;

        if discriminant < lift::<T>(0.0) {
            return Err(PhysicsError::NumericalInstability(
                "Radiative correction solver failed: Negative discriminant".into(),
            ));
        }

        let mw2_new = (mz2 + discriminant.sqrt()) / lift::<T>(2.0);
        let mw_new = mw2_new.sqrt();

        // Check convergence
        let mut target_accuracy = lift::<T>(1e-6);
        let rounding = lift::<T>(4.0) * T::epsilon() * mw_new;
        if rounding > target_accuracy {
            target_accuracy = rounding;
        }
        if (mw_new - mw).abs() < target_accuracy {
            mw = mw_new;
            converged = true;
            break;
        }

        mw = mw_new;
    }

    // Unlike the two Newton solves in `kernels/astro`, there is no second test to fall back on: a
    // fixed-point iteration's step size *is* its accuracy criterion, so an exhausted cap here means
    // the iterate is not known to be the solution. It is refused rather than returned.
    if !converged {
        return Err(PhysicsError::NotConverged(alloc::format!(
            "the electroweak W-mass fixed point did not converge in {max_iters} iterations"
        )));
    }

    // 3. Reconstruct Standard Delta R (referenced to alpha(0)) for UI Consistency
    // The loop condition is: 1 - Δr_std = (α(0) / α(M_Z)) * (1 - Δr_weak)
    // So: Δr_std = 1 - (α(0) / α(M_Z)) * (1 - Δr_weak)
    let term = (alpha_0 / alpha_mz) * (lift::<T>(1.0) - delta_r_weak);
    let delta_r_std = lift::<T>(1.0) - term;
    require_finite(
        &[delta_rho, delta_r_std, mw, sin2_eff],
        "Non-finite radiative correction",
    )?;

    Ok(RadiativeCorrections {
        delta_rho,
        delta_r: delta_r_std,
        w_mass_corrected: mw,
        sin2_theta_eff: sin2_eff,
    })
}
