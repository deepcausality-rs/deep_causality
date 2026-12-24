/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Every operation on the bit-packed vector, at the lengths either side of a word boundary and at
//! two word types, against a `Vec<bool>`.

use deep_causality_linear::{LinearError, LinearErrorEnum, PackedGf2, PackedGf2Vector};
use deep_causality_num::{Gf2, NaturalNumber};
use std::fmt::Debug;

const LENGTHS: [usize; 11] = [1, 7, 8, 9, 17, 63, 64, 65, 127, 128, 129];

/// Pseudo-random bits from SplitMix64.
fn random(seed: u64, len: usize) -> Vec<bool> {
    let mut state = seed;
    (0..len)
        .map(|_| {
            state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            (z ^ (z >> 31)) & 1 == 1
        })
        .collect()
}

fn support_of(bits: &[bool]) -> Vec<usize> {
    (0..bits.len()).filter(|&i| bits[i]).collect()
}

/// The entries, the counted ones and the support, all against the model. The weight counts whole
/// words, so a padding bit would show there.
fn check<W: NaturalNumber + Debug>(v: &PackedGf2Vector<W>, bits: &[bool], what: &str) {
    let support = support_of(bits);
    assert_eq!(v.len(), bits.len(), "{what}: length");
    assert_eq!(
        v.as_words().len(),
        bits.len().div_ceil(PackedGf2Vector::<W>::bits_per_word()),
        "{what}: words"
    );
    for (i, &b) in bits.iter().enumerate() {
        assert_eq!(v.get(i), Ok(Gf2::new(b)), "{what}: entry {i}");
    }
    assert_eq!(v.weight(), support.len(), "{what}: weight");
    assert_eq!(v.is_zero(), support.is_empty(), "{what}: is_zero");
    assert_eq!(v.support().collect::<Vec<_>>(), support, "{what}: support");
}

fn check_operations<W: NaturalNumber + Debug>(len: usize) {
    let build = |bits: &[bool]| {
        PackedGf2Vector::<W>::from_support(len, &support_of(bits)).expect("inside the length")
    };
    let zip = |a: &[bool], b: &[bool], f: fn(bool, bool) -> bool| -> Vec<bool> {
        a.iter().zip(b).map(|(&x, &y)| f(x, y)).collect()
    };
    let a = random(len as u64, len);
    let b = random(1000 + len as u64, len);
    let (pa, pb) = (build(&a), build(&b));
    check(&pa, &a, "from_support");

    // From all ones, so that `set` has to clear as well as set.
    let mut written = build(&vec![true; len]);
    check(&written, &vec![true; len], "all ones");
    for (i, &bit) in a.iter().enumerate() {
        written.set(i, Gf2::new(bit)).expect("inside the length");
    }
    assert_eq!(written, pa, "set");

    let sum = zip(&a, &b, |x, y| x != y);
    let meet = zip(&a, &b, |x, y| x && y);
    check(&pa.add(&pb).expect("equal lengths"), &sum, "add");
    check(&pa.intersect(&pb).expect("equal lengths"), &meet, "meet");
    let parity = support_of(&meet).len() % 2 == 1;
    assert_eq!(pa.inner(&pb), Ok(Gf2::new(parity)), "inner");
    assert_eq!(
        pa.inner(&pa),
        Ok(Gf2::new(pa.weight() % 2 == 1)),
        "over F2 a vector paired with itself is the parity of its weight"
    );
}

#[test]
fn test_every_operation_matches_the_bit_model() {
    for len in LENGTHS {
        check_operations::<u8>(len);
        check_operations::<u64>(len);
        check_operations::<u128>(len);
    }
}

/// `⟨a + b, c⟩ = ⟨a, c⟩ + ⟨b, c⟩`, and `⟨a, eᵢ⟩ = aᵢ`, which together determine the pairing.
#[test]
fn test_the_pairing_is_bilinear_and_reads_entries_off_the_basis() {
    for len in LENGTHS {
        let v = |seed: u64| {
            PackedGf2Vector::<u64>::from_support(len, &support_of(&random(seed, len)))
                .expect("inside the length")
        };
        let (a, b, c) = (v(1), v(2), v(3));
        let left = a.add(&b).expect("equal lengths").inner(&c);
        let right = a.inner(&c).expect("equal lengths") + b.inner(&c).expect("equal lengths");
        assert_eq!(left, Ok(right), "length {len}");
        for i in 0..len {
            let e = PackedGf2Vector::<u64>::from_support(len, &[i]).expect("inside the length");
            assert_eq!(a.inner(&e), a.get(i), "length {len}, entry {i}");
        }
    }
}

fn check_rows_and_columns<W: NaturalNumber + Debug>(rows: usize, cols: usize) {
    let bits = random(7, rows * cols);
    let cells: Vec<Gf2> = bits.iter().map(|&b| Gf2::new(b)).collect();
    let m = PackedGf2::<W>::from_slice(&cells, rows, cols).expect("the shape fits");
    for i in 0..rows {
        let row = PackedGf2Vector::from_row(&m, i).expect("inside the shape");
        check(&row, &bits[i * cols..(i + 1) * cols], "from_row");
    }
    for j in 0..cols {
        let expected: Vec<bool> = (0..rows).map(|i| bits[i * cols + j]).collect();
        let column = PackedGf2Vector::from_column(&m, j).expect("inside the shape");
        check(&column, &expected, "from_column");
    }
}

#[test]
fn test_rows_and_columns_of_a_rectangle_read_back() {
    for n in LENGTHS {
        check_rows_and_columns::<u8>(3, n);
        check_rows_and_columns::<u8>(n, 3);
        check_rows_and_columns::<u64>(3, n);
        check_rows_and_columns::<u64>(n, 3);
    }
}

#[test]
fn test_each_refusal_names_the_index_and_the_shape() {
    let out = |index, shape| LinearError(LinearErrorEnum::IndexOutOfBounds { index, shape });
    // Nine bits in two bytes: index 9 is inside the allocation and outside the length.
    let mut v = PackedGf2Vector::<u8>::zeros(9);
    assert_eq!(v.get(9), Err(out((9, 0), (9, 1))));
    assert_eq!(v.set(9, Gf2::ONE), Err(out((9, 0), (9, 1))));
    assert!(v.is_zero(), "a refused write leaves the vector alone");
    assert_eq!(
        PackedGf2Vector::<u8>::from_support(9, &[3, 9]),
        Err(out((9, 0), (9, 1)))
    );

    let m = PackedGf2::<u8>::from_slice(&[Gf2::ONE; 6], 2, 3).expect("the shape fits");
    assert_eq!(PackedGf2Vector::from_row(&m, 2), Err(out((2, 0), (2, 3))));
    assert_eq!(
        PackedGf2Vector::from_column(&m, 3),
        Err(out((0, 3), (2, 3)))
    );

    // Lengths 9 and 10 occupy the same number of bytes, so only the length tells them apart.
    let w = PackedGf2Vector::<u8>::zeros(10);
    let mismatch = LinearError(LinearErrorEnum::ShapeMismatch {
        left: (9, 1),
        right: (10, 1),
    });
    assert_eq!(v.add(&w), Err(mismatch.clone()));
    assert_eq!(v.intersect(&w), Err(mismatch.clone()));
    assert_eq!(v.inner(&w), Err(mismatch));
}
