/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_num::IntAsScalar;

macro_rules! test_splat {
    ($name:ident, $type:ty, $value:expr) => {
        #[test]
        fn $name() {
            let value: $type = $value;
            assert_eq!(<$type as IntAsScalar>::splat(value), value);
        }
    };
}

mod u32_as_scalar_tests {
    use super::*;

    test_splat!(splat_u32_pos, u32, 1);
    test_splat!(splat_u32_zero, u32, 0);
    test_splat!(splat_u32_max, u32, u32::MAX);
}

mod u64_as_scalar_tests {
    use super::*;

    test_splat!(splat_u64_pos, u64, 1);
    test_splat!(splat_u64_zero, u64, 0);
    test_splat!(splat_u64_max, u64, u64::MAX);
}

mod u8_as_scalar_tests {
    use super::*;

    test_splat!(splat_u8_pos, u8, 1);
    test_splat!(splat_u8_zero, u8, 0);
    test_splat!(splat_u8_max, u8, u8::MAX);
}

mod u16_as_scalar_tests {
    use super::*;

    test_splat!(splat_u16_pos, u16, 1);
    test_splat!(splat_u16_zero, u16, 0);
    test_splat!(splat_u16_max, u16, u16::MAX);
}

mod u128_as_scalar_tests {
    use super::*;

    test_splat!(splat_u128_pos, u128, 1);
    test_splat!(splat_u128_zero, u128, 0);
    test_splat!(splat_u128_max, u128, u128::MAX);
}
