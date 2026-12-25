/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! `CurvatureTensor` at every shipped real field.
//!
//! The other curvature tests are written at `f64` only, which cannot see an element bound that
//! excludes a scalar: `f32` is the one shipped scalar with no `From<f64>` impl, so a bound reading
//! `From<f64> + Into<f64>` would drop it silently. These cases run the same tensor at `f32`, `f64`
//! and `Float106`, so a bound admitting only some of them fails to compile here.
//!
//! The tensor is deliberately not flat. A flat tensor makes every quantity below zero, and a zero
//! is satisfied by a wrong constant as readily as by a right one.

use deep_causality_metric::Metric;
use deep_causality_num::{Float106, lift};
use deep_causality_topology::{CurvatureSymmetry, CurvatureTensor};

macro_rules! curvature_tensor_scalar_tests {
    ($ty:ty, $name:ident) => {
        mod $name {
            use super::*;

            /// The unit two-sphere in an orthonormal frame: `R^0_101 = R^1_010 = 1`, antisymmetric
            /// in the last pair.
            fn curved() -> CurvatureTensor<$ty> {
                CurvatureTensor::<$ty>::from_generator(
                    2,
                    Metric::Euclidean(2),
                    CurvatureSymmetry::Riemann,
                    |d, a, b, c| match (d, a, b, c) {
                        (0, 1, 0, 1) | (1, 0, 1, 0) => lift::<$ty>(1.0),
                        (0, 1, 1, 0) | (1, 0, 0, 1) => lift::<$ty>(-1.0),
                        _ => lift::<$ty>(0.0),
                    },
                )
            }

            #[test]
            fn flat_tensor_is_flat() {
                let flat = CurvatureTensor::<$ty>::flat(4);
                assert!(flat.is_flat());
                assert_eq!(flat.dim(), 4);
                assert_eq!(flat.ricci_scalar(), lift::<$ty>(0.0));
            }

            #[test]
            fn curved_tensor_is_not_flat() {
                // The negative control for `flat_tensor_is_flat`: `is_flat` compares against the
                // working type's epsilon, and a threshold that swallowed everything would pass
                // the flat case alone.
                assert!(!curved().is_flat());
                assert_eq!(curved().get(0, 1, 0, 1), lift::<$ty>(1.0));
            }

            /// Every value is a small integer, so each contraction is exact at every scalar.
            #[test]
            fn unit_sphere_contractions_are_exact() {
                let t = curved();
                let zero = lift::<$ty>(0.0);
                let one = lift::<$ty>(1.0);
                assert_eq!(t.ricci_tensor(), vec![one, zero, zero, one]);
                assert_eq!(t.ricci_scalar(), lift::<$ty>(2.0));
                assert_eq!(t.einstein_tensor(), vec![zero; 4]);
                assert_eq!(t.weyl_tensor(), vec![zero; 16]);
                assert_eq!(t.kretschmann_scalar(), lift::<$ty>(4.0));
                assert_eq!(
                    t.kretschmann_scalar_with_metric(&[one, zero, zero, one]),
                    lift::<$ty>(4.0)
                );
                assert_eq!(t.check_bianchi_identity(), zero);
            }

            #[test]
            fn contraction_reads_the_three_lower_slots_in_order() {
                let zero = lift::<$ty>(0.0);
                let one = lift::<$ty>(1.0);
                // R^d_cab w^c u^a v^b with u = e0, v = e1, w = e1 picks R^d_101.
                assert_eq!(
                    curved().contract(&[one, zero], &[zero, one], &[zero, one]),
                    vec![one, zero]
                );
            }
        }
    };
}

curvature_tensor_scalar_tests!(f32, at_f32);
curvature_tensor_scalar_tests!(f64, at_f64);
curvature_tensor_scalar_tests!(Float106, at_float106);
