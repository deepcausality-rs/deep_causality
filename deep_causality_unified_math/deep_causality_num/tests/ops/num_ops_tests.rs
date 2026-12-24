/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The operator bundles as bounds: each generic function below compiles only if the bundle carries
//! the operators its body uses, and each call checks the operator does what its symbol says.

use deep_causality_num::{NumAssignOps, NumOps, RefNum};

/// `NumOps` with a right operand and an output of its own.
fn ops<T, Rhs, Out>(a: T, b: Rhs) -> [Out; 5]
where
    T: NumOps<Rhs, Out> + Copy,
    Rhs: Copy,
{
    [a + b, a - b, a * b, a / b, a % b]
}

/// `RefNum`: references on the left, a value and then a reference on the right.
fn ref_ops<'a, T: Copy>(a: &'a T, b: &T) -> ([T; 5], [T; 5])
where
    &'a T: RefNum<T>,
{
    let v = *b;
    (
        [a + v, a - v, a * v, a / v, a % v],
        [a + b, a - b, a * b, a / b, a % b],
    )
}

fn assign_ops<T, Rhs>(a: T, b: Rhs) -> [T; 5]
where
    T: NumAssignOps<Rhs> + Copy,
    Rhs: Copy,
{
    let mut r = [a; 5];
    r[0] += b;
    r[1] -= b;
    r[2] *= b;
    r[3] /= b;
    r[4] %= b;
    r
}

macro_rules! test_bundles {
    ($name:ident, $ty:ty, $a:expr, $b:expr, $expected:expr) => {
        #[test]
        fn $name() {
            let (a, b): ($ty, $ty) = ($a, $b);
            let expected: [$ty; 5] = $expected;
            assert_eq!(ops(a, b), expected, "value op value");
            assert_eq!(ops(a, &b), expected, "value op reference");
            assert_eq!(ops(&a, b), expected, "reference op value");
            assert_eq!(ops(&a, &b), expected, "reference op reference");
            assert_eq!(ref_ops(&a, &b), (expected, expected), "RefNum");
            assert_eq!(assign_ops(a, b), expected, "assign value");
            assert_eq!(assign_ops(a, &b), expected, "assign reference");
        }
    };
}

test_bundles!(test_u32_operator_bundles, u32, 10, 3, [13, 7, 30, 3, 1]);
test_bundles!(
    test_i32_operator_bundles,
    i32,
    -10,
    3,
    [-7, -13, -30, -3, -1]
);
test_bundles!(
    test_f32_operator_bundles,
    f32,
    7.5,
    2.0,
    [9.5, 5.5, 15.0, 3.75, 1.5]
);
test_bundles!(
    test_f64_operator_bundles,
    f64,
    -7.5,
    2.0,
    [-5.5, -9.5, -15.0, -3.75, -1.5]
);
