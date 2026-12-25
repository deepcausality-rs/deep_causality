/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! # References
//! * WGS 84: equatorial radius and gravitational parameter, which includes the atmosphere.
//! * Moritz, H., "Geodetic Reference System 1980," J. Geod. 74, 128 (2000): definition of the mean
//!   radius, here rounded to 1 km.
//! * Capitaine, N., Guinot, B., & McCarthy, D. D., Astron. Astrophys. 355, 398 (2000): the Earth
//!   rotation angle advances by 1.00273781191135448 turns in a UT1 day of 86400 s.
//! * Tapley, B. D., et al., "The Joint Gravity Model 3," J. Geophys. Res. 101 (B12) (1996).

use crate::NEWTONIAN_CONSTANT_OF_GRAVITATION;

/// Gravity Mass Constant
pub const EARTH_GM: f64 = 3.986_004_418e14; // m^3 s^-2, gravitational parameter (WGS 84)

/// Gravitational acceleration
pub const EARTH_GRAVITY_ACCELERATION: f64 = 9.80665; // m s^-2 (exact)

// Derived from EARTH_GM / NEWTONIAN_CONSTANT_OF_GRAVITATION so the mass is
// self-consistent with the G used elsewhere in the crate. Recovering GM from
// observation and dividing by the same G must round-trip to this constant
// without a constants-mismatch bias (see the chronometric_gm_recovery example).
pub const EARTH_MASS_KG: f64 = EARTH_GM / NEWTONIAN_CONSTANT_OF_GRAVITATION;
pub const EARTH_RADIUS: f64 = 6_371_000.0; // Earth's mean radius in meters.
pub const EARTH_ROTATION_RATE: f64 = 7.292_115_146_706_979e-5; // rad/s, from the Earth rotation angle
pub const EARTH_ANGULAR_MOMENTUM: f64 = 5.86e33; // kg m^2 s^-1, C ω with C ≈ 0.3308 M R_e²

/// Earth's J2 Oblateness coefficient (JGM-3)
/// <https://www.sciencedirect.com/topics/engineering/oblateness>
pub const EARTH_J2: f64 = 1.082_63e-3;

/// Earth's Equatorial Radius (WGS-84)
pub const EARTH_RADIUS_EQUATORIAL: f64 = 6_378_137.0;
