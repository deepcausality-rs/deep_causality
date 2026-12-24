/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Quaternion rotations against the 3x3 matrices of the same rotations, which are built here from
//! Rodrigues' formula and from elementary axis rotations without any quaternion arithmetic.

use deep_causality_algebra::{DivisionAlgebra, Rotation};
use deep_causality_num::Float106;
use deep_causality_num_complex::{Quaternion, Quaternion64};
use std::f64::consts::{FRAC_PI_2, PI};

type Vec3 = [f64; 3];
type Mat3 = [[f64; 3]; 3];

/// Absolute error allowed on entries of size at most one: sixteen units of rounding.
const TOL: f64 = 16.0 * f64::EPSILON;

/// Unit axes along the coordinate directions and off them.
const AXES: [Vec3; 5] = [
    [1.0, 0.0, 0.0],
    [0.0, 1.0, 0.0],
    [0.0, 0.0, 1.0],
    [2.0 / 7.0, -3.0 / 7.0, 6.0 / 7.0],
    [-8.0 / 9.0, 4.0 / 9.0, -1.0 / 9.0],
];

/// `R = cos θ I + sin θ [n]× + (1 - cos θ) n nᵀ`.
fn rodrigues(n: Vec3, angle: f64) -> Mat3 {
    let (s, c) = angle.sin_cos();
    let cross = [[0.0, -n[2], n[1]], [n[2], 0.0, -n[0]], [-n[1], n[0], 0.0]];
    let mut r = [[0.0; 3]; 3];
    for (i, row) in r.iter_mut().enumerate() {
        for (j, entry) in row.iter_mut().enumerate() {
            let delta = if i == j { c } else { 0.0 };
            *entry = delta + s * cross[i][j] + (1.0 - c) * n[i] * n[j];
        }
    }
    r
}

fn mat_mul(a: Mat3, b: Mat3) -> Mat3 {
    std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum::<f64>()))
}

fn mat_vec(a: Mat3, v: Vec3) -> Vec3 {
    std::array::from_fn(|i| (0..3).map(|k| a[i][k] * v[k]).sum::<f64>())
}

fn assert_mat_close(a: Mat3, b: Mat3, tol: f64, label: &str) {
    for i in 0..3 {
        for j in 0..3 {
            assert!(
                (a[i][j] - b[i][j]).abs() <= tol,
                "{label}: entry ({i}, {j}) is {} and not {}",
                a[i][j],
                b[i][j]
            );
        }
    }
}

fn assert_quat_close(a: Quaternion64, b: Quaternion64, tol: f64, label: &str) {
    assert!((a - b).norm() <= tol, "{label}: {a} and not {b}");
}

/// The vector part of `q v q⁻¹`.
fn sandwich(q: Quaternion64, v: Vec3) -> Vec3 {
    let r = q * Quaternion::new(0.0, v[0], v[1], v[2]) * q.conjugate();
    [r.x, r.y, r.z]
}

#[test]
fn test_axis_angle_matrix_and_sandwich_are_the_same_rotation() {
    let v = [0.5, -0.25, 0.8];
    for axis in AXES {
        for angle in [-2.5, -FRAC_PI_2, 1e-9, 0.3, 2.0, PI, 4.0] {
            let q = Quaternion::from_axis_angle(axis, angle);
            let expected = rodrigues(axis, angle);
            let label = format!("axis {axis:?}, angle {angle}");
            assert_mat_close(q.to_rotation_matrix(), expected, TOL, &label);

            let (rotated, by_matrix) = (sandwich(q, v), mat_vec(expected, v));
            for i in 0..3 {
                assert!((rotated[i] - by_matrix[i]).abs() <= TOL, "{label}");
            }
        }
    }
}

/// The matrix of a product is the product of the matrices, in the same order.
#[test]
fn test_rotation_matrix_is_a_homomorphism() {
    let a = Quaternion::from_axis_angle(AXES[3], 1.1);
    let b = Quaternion::from_axis_angle(AXES[4], -2.3);
    let expected = mat_mul(a.to_rotation_matrix(), b.to_rotation_matrix());
    assert_mat_close((a * b).to_rotation_matrix(), expected, TOL, "ab");
}

/// The length of the axis does not matter, also where its square overflows or underflows.
#[test]
fn test_from_axis_angle_normalizes_the_axis() {
    let expected = Quaternion::from_axis_angle(AXES[3], 0.7);
    for scale in [7e-200, 7e-9, 7.0, 7e200] {
        let axis = AXES[3].map(|c| c * scale);
        assert_quat_close(
            Quaternion::from_axis_angle(axis, 0.7),
            expected,
            TOL,
            &format!("axis scaled by {scale:e}"),
        );
    }
}

/// `R = Rz(yaw) Ry(pitch) Rx(roll)`.
#[test]
fn test_euler_angles_compose_roll_then_pitch_then_yaw() {
    let angles = [
        (0.3, -0.7, 1.9),
        (-2.8, 1.2, -0.4),
        (1.0, FRAC_PI_2, 0.5),
        (0.6, -FRAC_PI_2, 3.0),
    ];
    for (roll, pitch, yaw) in angles {
        let expected = mat_mul(
            rodrigues([0.0, 0.0, 1.0], yaw),
            mat_mul(
                rodrigues([0.0, 1.0, 0.0], pitch),
                rodrigues([1.0, 0.0, 0.0], roll),
            ),
        );
        let q = Quaternion::from_euler_angles(roll, pitch, yaw);
        assert_mat_close(
            q.to_rotation_matrix(),
            expected,
            TOL,
            &format!("({roll}, {pitch}, {yaw})"),
        );
        assert!((q.norm() - 1.0).abs() <= TOL);
    }
}

// ---- Axis and angle -----------------------------------------------------------------------------

/// The round trip holds to relative precision from an angle of `1e-150` up to `π`.
#[test]
fn test_axis_angle_round_trip_over_the_whole_range() {
    for axis in AXES {
        for angle in [
            1e-150,
            1e-12,
            1e-8,
            3e-8,
            1e-4,
            0.5,
            FRAC_PI_2,
            3.0,
            PI - 1e-9,
        ] {
            let (n, a) = Quaternion::from_axis_angle(axis, angle).to_axis_angle();
            assert!(
                (a - angle).abs() <= TOL * angle,
                "angle {angle:e} came back as {a:e}"
            );
            for i in 0..3 {
                assert!(
                    (n[i] - axis[i]).abs() <= TOL,
                    "axis {axis:?} came back as {n:?} at angle {angle:e}"
                );
            }
        }
    }
}

/// `q` and `-q` are the same rotation. An angle beyond `π` returns as `2π - angle` about `-axis`.
#[test]
fn test_axis_angle_is_reduced_to_the_half_turn() {
    let q = Quaternion::from_axis_angle(AXES[3], 4.0);
    assert!(q.w < 0.0);
    for r in [q, -q] {
        let (n, a) = r.to_axis_angle();
        assert!((a - (2.0 * PI - 4.0)).abs() <= TOL);
        for i in 0..3 {
            assert!((n[i] + AXES[3][i]).abs() <= TOL);
        }
    }
}

#[test]
fn test_axis_angle_of_a_small_rotation_in_float106() {
    let angle = Float106::from_raw(1e-20, 0.0);
    let (zero, one) = (Float106::from_raw(0.0, 0.0), Float106::from_raw(1.0, 0.0));
    let (n, a) = Quaternion::from_axis_angle([zero, one, zero], angle).to_axis_angle();
    assert!(((a - angle) / angle).hi().abs() < 1e-30);
    assert_eq!((n[0].hi(), n[1].hi(), n[2].hi()), (0.0, 1.0, 0.0));
}

// ---- Rotation trait -----------------------------------------------------------------------------

/// `rotate_*` multiplies by the rotor from the left, so its matrix is applied last.
#[test]
fn test_rotate_applies_the_elementary_rotation_last() {
    let q = Quaternion::from_axis_angle(AXES[4], 0.9);
    let m = rodrigues(AXES[4], 0.9);
    let angle = 0.7;
    let cases = [
        (q.rotate_x(angle), AXES[0]),
        (q.rotate_y(angle), AXES[1]),
        (q.rotate_z(angle), AXES[2]),
    ];
    for (rotated, axis) in cases {
        let expected = mat_mul(rodrigues(axis, angle), m);
        assert_mat_close(
            rotated.to_rotation_matrix(),
            expected,
            TOL,
            &format!("about {axis:?}"),
        );
    }
}

// ---- Spherical interpolation --------------------------------------------------------------------

/// Along a fixed axis `slerp` interpolates the angle linearly, for separations from `1e-12`, where
/// it falls back to a normalized linear blend, up to almost a half turn.
#[test]
fn test_slerp_moves_at_constant_angular_speed() {
    let start = Quaternion::from_axis_angle(AXES[4], 0.4);
    for separation in [1e-12, 1e-8, 2.9e-8, 3.1e-8, 1e-7, 1e-3, 1.0, 3.1] {
        let end = Quaternion::from_axis_angle(AXES[3], separation) * start;
        for t in [0.0, 0.1, 0.5, 0.75, 1.0] {
            let expected = Quaternion::from_axis_angle(AXES[3], t * separation) * start;
            let label = format!("separation {separation:e}, t = {t}");
            assert_quat_close(start.slerp(&end, t), expected, TOL, &label);
            // The negated target is the same rotation, and the path to it is the same short one.
            assert_quat_close(start.slerp(&-end, t), expected, TOL, &label);
            assert_quat_close(
                end.slerp(&start, 1.0 - t),
                expected,
                TOL,
                &format!("reversed, {label}"),
            );
        }
    }
}

/// Beyond a half turn the short way round leads through the negated target.
#[test]
fn test_slerp_takes_the_shorter_arc() {
    let start = Quaternion::<f64>::identity();
    let end = Quaternion::from_axis_angle(AXES[3], 2.0 * PI - 1.0);
    let expected = Quaternion::from_axis_angle(AXES[3], -0.25);
    assert_quat_close(start.slerp(&end, 0.25), expected, TOL, "short arc");
}

/// Orthogonal quaternions are a half turn apart; at `t = 1/3` the blend is `(√3/2, 1/2)`.
#[test]
fn test_slerp_between_orthogonal_quaternions() {
    let q = Quaternion::<f64>::identity().slerp(&Quaternion::new(0.0, 0.0, 1.0, 0.0), 1.0 / 3.0);
    let expected = Quaternion::new(3f64.sqrt() / 2.0, 0.0, 0.5, 0.0);
    assert_quat_close(q, expected, TOL, "t = 1/3");
}

/// At `w = 0` the axis is the vector part itself, not its negative, and the angle is a half turn.
#[test]
fn test_axis_angle_of_a_pure_quaternion_keeps_the_axis() {
    let (axis, angle) = Quaternion::new(0.0, 3.0, 0.0, -4.0).to_axis_angle();
    assert_eq!(axis, [0.6, 0.0, -0.8]);
    assert_eq!(angle, PI);
}

/// Neither the length of an axis nor that of a quaternion changes the rotation, also where the
/// length is not representable.
#[test]
fn test_axis_angle_with_a_norm_that_overflows() {
    let m = f64::MAX;
    let axis = [1.0, -1.0, 1.0].map(|c| c / 3f64.sqrt());
    let q = Quaternion::from_axis_angle([m, -m, m], 1.0);
    let expected = Quaternion::from_axis_angle([1.0, -1.0, 1.0], 1.0);
    assert_quat_close(q, expected, TOL, "from_axis_angle");

    // The half angle has the tangent |v|/w = √3.
    let (got, angle) = Quaternion::new(m, m, -m, m).to_axis_angle();
    assert!((angle - 2.0 * PI / 3.0).abs() <= TOL, "{angle}");
    for (got, want) in got.into_iter().zip(axis) {
        assert!((got - want).abs() <= TOL, "{got}, want {want}");
    }
}

/// A `NaN` is not a rotation.
#[test]
fn test_axis_angle_of_a_nan_scalar_part() {
    let (axis, angle) = Quaternion::new(f64::NAN, 0.0, 0.0, 0.0).to_axis_angle();
    assert!(axis.into_iter().all(f64::is_nan), "{axis:?}");
    assert!(angle.is_nan());
}
