/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for the Sobol low-discrepancy sequence.
//!
//! Reference points were produced by `scipy.stats.qmc.Sobol(d, scramble=False, bits=32)`;
//! the values are exact dyadic rationals, so equality is checked exactly.

use deep_causality_num::{BFloat16, Float106};
use deep_causality_rand::{MAX_SOBOL_DIM, RngCore, RngError, SobolSequence, Xoshiro256};

/// A uniform `[0, 1)` from one machine word.
///
/// Built here rather than drawn through a distribution: this crate supplies entropy and Sobol
/// points, and a test of Sobol's discrepancy should not reach past that for its own baseline.
fn unit_from_word<R: RngCore + ?Sized>(rng: &mut R) -> f64 {
    (rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64
}

#[test]
fn test_matches_scipy_reference_d4() {
    let s = SobolSequence::new(4).unwrap();
    let refs: &[(u64, [f64; 4])] = &[
        (0, [0.0, 0.0, 0.0, 0.0]),
        (1, [0.5, 0.5, 0.5, 0.5]),
        (2, [0.75, 0.25, 0.25, 0.25]),
        (3, [0.25, 0.75, 0.75, 0.75]),
        (5, [0.875, 0.875, 0.125, 0.375]),
        (8, [0.1875, 0.3125, 0.9375, 0.4375]),
        (13, [0.8125, 0.6875, 0.8125, 0.0625]),
    ];
    for (idx, expected) in refs {
        for (d, e) in expected.iter().enumerate() {
            assert_eq!(
                s.coordinate::<f64>(*idx, d),
                *e,
                "mismatch at index {idx}, dim {d}"
            );
        }
    }
}

#[test]
fn test_coordinates_in_unit_interval() {
    let s = SobolSequence::new(MAX_SOBOL_DIM).unwrap();
    for idx in 0..1024u64 {
        for d in 0..MAX_SOBOL_DIM {
            let x = s.coordinate::<f64>(idx, d);
            assert!((0.0..1.0).contains(&x), "x={x} out of [0,1) at {idx},{d}");
        }
    }
}

#[test]
fn test_point_matches_coordinate() {
    let s = SobolSequence::new(4).unwrap();
    // Point 5 has distinct values in dimensions 1, 2 and 3. The slice is longer than the
    // dimension, and the excess stays untouched.
    let mut out = [-1.0; 6];
    s.point::<f64>(5, &mut out);
    assert_eq!(out, [0.875, 0.875, 0.125, 0.375, -1.0, -1.0]);
    for (d, v) in out.iter().enumerate().take(4) {
        assert_eq!(*v, s.coordinate::<f64>(5, d));
    }
}

#[test]
fn test_dimension_cap_and_accessor() {
    assert_eq!(
        SobolSequence::new(0).err(),
        Some(RngError::UnsupportedDimension {
            dimension: 0,
            max: 16
        })
    );
    assert_eq!(
        SobolSequence::new(MAX_SOBOL_DIM + 1).err(),
        Some(RngError::UnsupportedDimension {
            dimension: 17,
            max: 16
        })
    );
    assert_eq!(
        SobolSequence::new_shifted(0, 1).err(),
        Some(RngError::UnsupportedDimension {
            dimension: 0,
            max: 16
        })
    );
    assert_eq!(SobolSequence::new_shifted(3, 1).unwrap().dim(), 3);
    assert_eq!(
        SobolSequence::new(MAX_SOBOL_DIM).unwrap().dim(),
        MAX_SOBOL_DIM
    );
}

#[test]
fn test_shift_different_seeds_differ() {
    let a = SobolSequence::new_shifted(4, 1).unwrap();
    let b = SobolSequence::new_shifted(4, 2).unwrap();
    // At least one coordinate over a small batch must differ.
    let differ = (0..32u64)
        .any(|idx| (0..4).any(|d| a.coordinate::<f64>(idx, d) != b.coordinate::<f64>(idx, d)));
    assert!(differ, "different seeds produced identical sequences");
}

#[test]
fn test_shifted_coordinates_still_in_unit_interval() {
    let s = SobolSequence::new_shifted(MAX_SOBOL_DIM, 777).unwrap();
    for idx in 0..256u64 {
        for d in 0..MAX_SOBOL_DIM {
            assert!((0.0..1.0).contains(&s.coordinate::<f64>(idx, d)));
        }
    }
}

/// Warnock L2 star discrepancy in 2D (lower is better).
fn l2_star_discrepancy_2d(pts: &[(f64, f64)]) -> f64 {
    let n = pts.len() as f64;
    let s = 2i32;
    let mut sum1 = 0.0;
    for &(x, y) in pts {
        sum1 += (1.0 - x * x) * (1.0 - y * y);
    }
    let mut sum2 = 0.0;
    for &(xi, yi) in pts {
        for &(xk, yk) in pts {
            sum2 += (1.0 - xi.max(xk)) * (1.0 - yi.max(yk));
        }
    }
    let term = 2.0_f64.powi(1 - s) / n * sum1;
    sum2 / (n * n) - term + 3.0_f64.powi(-s)
}

#[test]
fn test_discrepancy_lower_than_pseudo_random() {
    const N: usize = 256;
    let s = SobolSequence::new(2).unwrap();
    let sobol: Vec<(f64, f64)> = (0..N as u64)
        .map(|i| (s.coordinate::<f64>(i, 0), s.coordinate::<f64>(i, 1)))
        .collect();

    // Deterministic pseudo-random baseline.
    let mut rng = Xoshiro256::from_seed(12345);
    let random: Vec<(f64, f64)> = (0..N)
        .map(|_| (unit_from_word(&mut rng), unit_from_word(&mut rng)))
        .collect();

    let d_sobol = l2_star_discrepancy_2d(&sobol);
    let d_random = l2_star_discrepancy_2d(&random);
    assert!(
        d_sobol < d_random,
        "Sobol discrepancy {d_sobol:e} not below pseudo-random {d_random:e}"
    );
}

#[test]
fn test_exact_stratification_in_quadrants() {
    // For N = 2^k points, Sobol places exactly N/4 in each half-open quadrant of the unit square.
    const N: u64 = 256;
    let s = SobolSequence::new(2).unwrap();
    let mut counts = [0u32; 4];
    for i in 0..N {
        let x = s.coordinate::<f64>(i, 0);
        let y = s.coordinate::<f64>(i, 1);
        let q = (if x < 0.5 { 0 } else { 1 }) + (if y < 0.5 { 0 } else { 2 });
        counts[q] += 1;
    }
    assert_eq!(counts, [64, 64, 64, 64]);
}

// ---------------------------------------------------------------------------------------------
// The scalar is the caller's; the resolution is the sequence's
// ---------------------------------------------------------------------------------------------

#[test]
fn a_wider_scalar_carries_the_same_coordinate() {
    // The coordinate is a 32-bit integer over `2^32`, which `f64` holds exactly. Asking for it at
    // `Float106` therefore cannot refine it: the two agree bit for bit, and a test asserting they
    // agree to some tolerance would be weaker than the truth.
    //
    // This is what "fixed width" means here. Precision as a parameter lets a caller choose the
    // scalar their arithmetic runs in; it does not invent bits the sequence never had.
    let s = SobolSequence::new_shifted(4, 0xC0FFEE).unwrap();
    for idx in [0u64, 1, 2, 3, 17, 255, 4096, 65_535, 1_000_000] {
        for d in 0..4 {
            let narrow: f64 = s.coordinate(idx, d);
            let wide: Float106 = s.coordinate(idx, d);
            assert_eq!(
                wide,
                Float106::from(narrow),
                "point {idx}, dimension {d}: the wide coordinate carries something the narrow one does not"
            );
        }
    }
}

#[test]
fn a_narrower_scalar_rounds_the_coordinate_away() {
    // `f32` keeps 24 significand bits against the sequence's 32. In dimension 0, the van der
    // Corput sequence in Gray-code order, `gray(i) = 1 | 1 << 31` gives `2^-1 + 2^-32`, which
    // `f32` cannot tell from point 1 at `2^-1`.
    let s = SobolSequence::new(1).unwrap();
    let far = index_with_gray_code(1 | 1 << 31);
    assert_eq!(s.coordinate::<f64>(1, 0), 0.5);
    assert_eq!(s.coordinate::<f64>(far, 0), 0.5 + 2f64.powi(-32));
    assert_eq!(s.coordinate::<f32>(1, 0), 0.5);
    assert_eq!(s.coordinate::<f32>(far, 0), 0.5);
}

#[test]
fn a_narrow_coordinate_stays_below_one() {
    // The all-ones Gray code gives `1 - 2^-32` in dimension 0, which rounds to 1 at both narrow
    // scalars. The coordinate is then the largest value below one, `1 - 2^-p` at precision `p`.
    let s = SobolSequence::new(1).unwrap();
    let last = index_with_gray_code(0xFFFF_FFFF);
    assert_eq!(s.coordinate::<f64>(last, 0), 1.0 - 2f64.powi(-32));
    assert_eq!(s.coordinate::<f32>(last, 0), 1.0 - 2f32.powi(-24));
    assert_eq!(
        s.coordinate::<BFloat16>(last, 0),
        BFloat16::from(1.0 - 2f64.powi(-8))
    );

    // `BFloat16` meets such points early in every dimension.
    let s = SobolSequence::new(MAX_SOBOL_DIM).unwrap();
    for idx in 0..1024 {
        for d in 0..MAX_SOBOL_DIM {
            let x: BFloat16 = s.coordinate(idx, d);
            assert!(x < BFloat16::from(1.0), "point {idx}, dimension {d}");
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The construction and its net properties
// ---------------------------------------------------------------------------------------------

/// The index whose Gray code is `gray`: the prefix XOR of its bits.
fn index_with_gray_code(gray: u64) -> u64 {
    (0..32).fold(0, |acc, shift| acc ^ (gray >> shift))
}

/// The 32-bit integer behind a coordinate.
fn bits(s: &SobolSequence, index: u64, dim: usize) -> u32 {
    (s.coordinate::<f64>(index, dim) * 2f64.powi(32)) as u32
}

/// Degree `s`, coefficients `a` and initial numbers `m` of dimensions 2 to 16 from
/// `new-joe-kuo-6.21201` (S. Joe and F. Y. Kuo, "Constructing Sobol sequences with better
/// two-dimensional projections", SIAM J. Sci. Comput. 30, 2635-2654, 2008).
const JOE_KUO: [(usize, u64, &[u64]); 15] = [
    (1, 0, &[1]),
    (2, 1, &[1, 3]),
    (3, 1, &[1, 3, 1]),
    (3, 2, &[1, 1, 1]),
    (4, 1, &[1, 1, 3, 3]),
    (4, 4, &[1, 3, 5, 13]),
    (5, 2, &[1, 1, 5, 5, 17]),
    (5, 4, &[1, 1, 5, 5, 5]),
    (5, 7, &[1, 1, 7, 11, 19]),
    (5, 11, &[1, 1, 5, 1, 1]),
    (5, 13, &[1, 1, 1, 3, 11]),
    (5, 14, &[1, 3, 5, 5, 31]),
    (6, 1, &[1, 3, 3, 9, 7, 49]),
    (6, 13, &[1, 1, 1, 15, 21, 21]),
    (6, 16, &[1, 3, 1, 13, 27, 49]),
];

#[test]
fn test_direction_numbers_follow_the_joe_kuo_recurrence() {
    // The point whose Gray code is `1 << k` is the direction number `V[k] = m_k * 2^(31 - k)`,
    // and `m_k = 2 a_1 m_{k-1} ^ 4 a_2 m_{k-2} ^ ... ^ 2^s m_{k-s} ^ m_{k-s}`.
    let sobol = SobolSequence::new(MAX_SOBOL_DIM).unwrap();
    for k in 0..32 {
        let index = index_with_gray_code(1 << k);
        assert_eq!(
            bits(&sobol, index, 0),
            1 << (31 - k),
            "dimension 0, k = {k}"
        );
    }
    for (row, (degree, coefficients, initial)) in JOE_KUO.into_iter().enumerate() {
        let mut m = initial.to_vec();
        for k in degree..32 {
            let mut next = m[k - degree] ^ (m[k - degree] << degree);
            for j in 1..degree {
                if coefficients >> (degree - 1 - j) & 1 == 1 {
                    next ^= m[k - j] << j;
                }
            }
            m.push(next);
        }
        for (k, m_k) in m.into_iter().enumerate() {
            let index = index_with_gray_code(1 << k);
            assert_eq!(
                u64::from(bits(&sobol, index, row + 1)),
                m_k << (31 - k),
                "dimension {}, k = {k}",
                row + 1
            );
        }
    }
}

#[test]
fn test_every_dimension_is_a_net_in_base_two() {
    // Each of the first `2^m` points falls in its own interval of length `2^-m`, in every
    // dimension, and so does each later block of `2^m`. A digital shift permutes the intervals.
    for s in [
        SobolSequence::new(MAX_SOBOL_DIM).unwrap(),
        SobolSequence::new_shifted(MAX_SOBOL_DIM, 777).unwrap(),
    ] {
        for m in [1u32, 4, 10] {
            let n = 1u64 << m;
            for block in [0, 5] {
                for d in 0..MAX_SOBOL_DIM {
                    let mut hit = vec![false; n as usize];
                    for i in block * n..(block + 1) * n {
                        let cell = (s.coordinate::<f64>(i, d) * n as f64) as usize;
                        assert!(!hit[cell], "dimension {d}, m = {m}: cell {cell} hit twice");
                        hit[cell] = true;
                    }
                }
            }
        }
    }
}

#[test]
fn test_the_first_two_dimensions_form_a_zero_m_two_net() {
    // Every elementary box `2^-a` by `2^-(m - a)` holds exactly one of the first `2^m` points.
    let s = SobolSequence::new(2).unwrap();
    let m = 8;
    for a in 0..=m {
        let (columns, rows) = (1usize << a, 1usize << (m - a));
        let mut hit = vec![false; columns * rows];
        for i in 0..1u64 << m {
            let column = (s.coordinate::<f64>(i, 0) * columns as f64) as usize;
            let row = (s.coordinate::<f64>(i, 1) * rows as f64) as usize;
            let cell = column * rows + row;
            assert!(!hit[cell], "a = {a}: box ({column}, {row}) hit twice");
            hit[cell] = true;
        }
    }
}

#[test]
fn test_the_shift_is_one_xor_per_dimension_from_the_seed() {
    // Point 0 is the origin, so its shifted coordinates are the shifts themselves: successive
    // 32-bit draws of the seeded generator. Every other point is XORed with the same shift.
    let plain = SobolSequence::new(4).unwrap();
    let shifted = SobolSequence::new_shifted(4, 0xC0FFEE).unwrap();
    let mut rng = Xoshiro256::from_seed(0xC0FFEE);
    for d in 0..4 {
        let shift = rng.next_u32();
        for idx in 0..256 {
            assert_eq!(
                bits(&shifted, idx, d),
                bits(&plain, idx, d) ^ shift,
                "point {idx}, dimension {d}"
            );
        }
    }
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "dimension index out of range")]
fn test_a_dimension_index_at_the_dimension_is_refused() {
    let _ = SobolSequence::new(2).unwrap().coordinate::<f64>(0, 2);
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "index exceeds the 2^32 period")]
fn test_an_index_at_the_period_is_refused() {
    let _ = SobolSequence::new(1).unwrap().coordinate::<f64>(1 << 32, 0);
}

#[cfg(debug_assertions)]
#[test]
#[should_panic(expected = "output slice shorter than dim")]
fn test_a_short_output_slice_is_refused() {
    SobolSequence::new(3).unwrap().point(0, &mut [0.0f64; 2]);
}
