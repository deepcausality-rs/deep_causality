/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Field arithmetic, and the exactness that is the whole point of the type.

use deep_causality_num::{One, Zero};
use deep_causality_num_rational::Rational;

/// `n/d` in lowest terms with a positive denominator, for `d != 0`.
fn lowest_terms(n: i32, d: i32) -> (i32, i32) {
    let (mut a, mut b) = (n.abs(), d.abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    (n / a * d.signum(), d.abs() / a)
}

/// Every distinct rational `n/d` with `|n| <= max_num` and `1 <= d <= max_den`.
fn reduced_fractions(max_num: i32, max_den: i32) -> Vec<Rational<i64>> {
    (1..=max_den)
        .flat_map(|d| (-max_num..=max_num).map(move |n| (n, d)))
        .filter(|&(n, d)| lowest_terms(n, d) == (n, d))
        .map(|(n, d)| Rational::new(i64::from(n), i64::from(d)))
        .collect()
}

#[test]
fn addition_is_exact_where_floating_point_is_not() {
    let third = Rational::new(1_i64, 3);
    assert_eq!(third + third + third, Rational::one());

    // The canonical binary-float failure, which ℚ simply does not have.
    assert_ne!(0.1_f64 + 0.2_f64, 0.3_f64);
    assert_eq!(
        Rational::new(1_i64, 10) + Rational::new(2_i64, 10),
        Rational::new(3_i64, 10)
    );
}

#[test]
fn addition_uses_the_least_common_denominator() {
    // 1/6 + 1/4 = 5/12, not 10/24: the shared factor 2 is cancelled before multiplying.
    let sum = Rational::new(1_i64, 6) + Rational::new(1_i64, 4);
    assert_eq!(*sum.numer(), 5);
    assert_eq!(*sum.denom(), 12);
}

#[test]
fn subtraction_is_addition_of_the_negation() {
    let a = Rational::new(3_i64, 4);
    let b = Rational::new(1_i64, 4);
    assert_eq!(a - b, Rational::new(1_i64, 2));
    assert_eq!(a - a, Rational::zero());
    assert_eq!(b - a, Rational::new(-1_i64, 2));
}

#[test]
fn multiplication_cross_cancels() {
    // 2/3 · 3/2 = 1 exactly, with no intermediate 6/6.
    assert_eq!(
        Rational::new(2_i64, 3) * Rational::new(3_i64, 2),
        Rational::one()
    );
    assert_eq!(
        Rational::new(3_i64, 4) * Rational::new(2_i64, 5),
        Rational::new(3_i64, 10)
    );
}

#[test]
fn multiplication_by_zero_annihilates() {
    let a = Rational::new(7_i64, 9);
    assert_eq!(a * Rational::zero(), Rational::zero());
    assert_eq!(Rational::zero() * a, Rational::<i64>::zero());
}

#[test]
fn division_is_multiplication_by_the_reciprocal() {
    let a = Rational::new(3_i64, 4);
    let b = Rational::new(2_i64, 5);
    assert_eq!(a / b, a * b.recip());
    assert_eq!(a / b, Rational::new(15_i64, 8));
    assert_eq!(a / a, Rational::one());
}

#[test]
#[should_panic(expected = "division by zero")]
fn division_by_zero_panics() {
    let _ = Rational::new(1_i64, 2) / Rational::zero();
}

#[test]
fn negation_preserves_the_invariants() {
    let a = Rational::new(3_i64, 4);
    let n = -a;
    assert_eq!(*n.numer(), -3);
    assert_eq!(*n.denom(), 4, "the denominator stays positive");
    assert_eq!(-n, a, "negation is an involution");
    assert_eq!(-Rational::<i64>::zero(), Rational::zero());
}

#[test]
fn every_non_zero_element_has_an_inverse() {
    // The field axiom, checked across a spread of values.
    for n in -10_i64..=10 {
        for d in 1_i64..=10 {
            if n == 0 {
                continue;
            }
            let r = Rational::new(n, d);
            assert_eq!(r * r.recip(), Rational::one(), "failed for {n}/{d}");
            assert_eq!(r.recip(), Rational::new(d, n), "not canonical for {n}/{d}");
        }
    }
}

#[test]
fn zero_is_the_one_element_without_an_inverse() {
    assert_eq!(Rational::<i64>::zero().checked_recip(), None);
    assert!(Rational::new(1_i64, 2).checked_recip().is_some());
}

#[test]
#[should_panic(expected = "recip called on zero")]
fn recip_panics_on_zero() {
    let _ = Rational::<i64>::zero().recip();
}

#[test]
fn assign_operators_agree_with_their_binary_forms() {
    let a = Rational::new(3_i64, 4);
    let b = Rational::new(1_i64, 6);

    let mut x = a;
    x += b;
    assert_eq!(x, a + b);

    let mut x = a;
    x -= b;
    assert_eq!(x, a - b);

    let mut x = a;
    x *= b;
    assert_eq!(x, a * b);

    let mut x = a;
    x /= b;
    assert_eq!(x, a / b);
}

#[test]
fn sum_and_product_fold_over_the_identities() {
    let terms = [
        Rational::new(1_i64, 2),
        Rational::new(1_i64, 3),
        Rational::new(1_i64, 6),
    ];
    let total: Rational<i64> = terms.into_iter().sum();
    assert_eq!(total, Rational::one());

    let factors = [
        Rational::new(2_i64, 3),
        Rational::new(5_i64, 7),
        Rational::new(-1_i64, 2),
    ];
    let product: Rational<i64> = factors.into_iter().product();
    assert_eq!(product, Rational::new(-5_i64, 21));

    // Empty folds give the identities.
    let empty: Rational<i64> = core::iter::empty::<Rational<i64>>().sum();
    assert_eq!(empty, Rational::zero());
    let empty: Rational<i64> = core::iter::empty::<Rational<i64>>().product();
    assert_eq!(empty, Rational::one());
}

#[test]
fn cross_cancellation_delays_overflow() {
    // `big` exceeds sqrt(i64::MAX) — 3_037_000_500² is 9_223_372_037_000_250_000, just past
    // i64::MAX at 9_223_372_036_854_775_807 — so a naive `b * d` on a common denominator would
    // overflow immediately. Cancelling the shared factor first keeps the denominator at `big`
    // throughout.
    let big = 3_037_000_500_i64;
    assert!(
        i128::from(big) * i128::from(big) > i128::from(i64::MAX),
        "the constant must exceed sqrt(i64::MAX), or the naive product would not overflow and \
         this test would pass without exercising the property it names"
    );
    let x = Rational::new(1_i64, big);
    let mut acc = Rational::zero();
    for _ in 0..64 {
        acc += x;
    }
    assert_eq!(acc, Rational::new(64_i64, big));
}

#[test]
fn the_field_laws_hold_over_a_generated_family() {
    // Every reduced n/d with |n| ≤ 5 and d ≤ 6: both signs, zero, integers and proper fractions,
    // with equal, coprime and partly shared denominators.
    let family = reduced_fractions(5, 6);
    let (zero, one) = (Rational::<i64>::zero(), Rational::<i64>::one());
    for &a in &family {
        assert_eq!(a + zero, a);
        assert_eq!(a * one, a);
        assert_eq!(a + (-a), zero);
        for &b in &family {
            assert_eq!(a + b, b + a, "a = {a}, b = {b}");
            assert_eq!(a * b, b * a, "a = {a}, b = {b}");
            assert_eq!((a - b) + b, a, "a = {a}, b = {b}");
            assert_eq!(-(a + b), (-a) + (-b), "a = {a}, b = {b}");
            if !b.is_zero() {
                assert_eq!((a / b) * b, a, "a = {a}, b = {b}");
            }
            for &c in &family {
                assert_eq!((a + b) + c, a + (b + c), "a = {a}, b = {b}, c = {c}");
                assert_eq!((a * b) * c, a * (b * c), "a = {a}, b = {b}, c = {c}");
                assert_eq!(a * (b + c), a * b + a * c, "a = {a}, b = {b}, c = {c}");
            }
        }
    }
}

#[test]
fn the_operators_match_exact_integer_arithmetic_across_a_narrow_width() {
    // A sample of all canonical `Rational<i8>` values, reaching both ends of the range, against
    // the textbook formulas in `i32`, where no product of two `i8` values overflows. Comparing
    // components also pins canonical form: reduced, positive denominator, zero as 0/1.
    let all: Vec<Rational<i8>> = (1..=i8::MAX)
        .flat_map(|d| (-i8::MAX..=i8::MAX).filter_map(move |n| Rational::try_new(n, d)))
        .collect();
    let mut sample: Vec<Rational<i8>> = all.iter().copied().step_by(61).collect();
    for (n, d) in [
        (0, 1),
        (1, 1),
        (-1, 1),
        (127, 1),
        (-127, 1),
        (1, 127),
        (-1, 127),
        (127, 2),
    ] {
        sample.push(Rational::new(n, d));
    }
    let parts = |r: Rational<i8>| (i32::from(*r.numer()), i32::from(*r.denom()));
    let max = i32::from(i8::MAX);
    let fits = |(n, d): (i32, i32)| n.abs() <= max && d <= max;

    let (mut sums, mut products, mut quotients) = (0, 0, 0);
    for &x in &sample {
        for &y in &sample {
            let ((a, b), (c, d)) = (parts(x), parts(y));

            // Multiplication and division are exact whenever the answer is representable.
            let product = lowest_terms(a * c, b * d);
            if fits(product) {
                assert_eq!(parts(x * y), product, "{x} * {y}");
                products += 1;
            }
            if c != 0 {
                let quotient = lowest_terms(a * d, b * c);
                if fits(quotient) {
                    assert_eq!(parts(x / y), quotient, "{x} / {y}");
                    quotients += 1;
                }
            }

            // Addition also needs the least common denominator to fit: the bound documented on
            // `Add`. The two integer parts then sum to a value in range whenever the answer is.
            // `b/d` in lowest terms is `b'/d'`, and lcm(b, d) = b · d'.
            let lcm = b * lowest_terms(b, d).1;
            for (sign, op) in [(1, "+"), (-1, "-")] {
                let c = sign * c;
                let exact = lowest_terms(a * d + c * b, b * d);
                if fits(exact) && lcm <= max {
                    let got = if sign == 1 { x + y } else { x - y };
                    assert_eq!(parts(got), exact, "{x} {op} {y}");
                    sums += 1;
                }
            }
        }
    }
    // The filters leave a substantial part of the grid.
    assert!(
        sums > 1_000 && products > 1_000 && quotients > 1_000,
        "{sums} sums, {products} products, {quotients} quotients"
    );
}

#[test]
#[should_panic(expected = "no canonical form")]
fn a_product_equal_to_the_signed_minimum_panics() {
    // -16 · 8 = -128 fits in an `i8` but is excluded from the numerator.
    let _ = Rational::from_integer(-16_i8) * Rational::from_integer(8_i8);
}

#[test]
#[should_panic(expected = "no canonical form")]
fn a_quotient_whose_denominator_needs_the_signed_minimum_panics() {
    // (1/16) / (-8) = -1/128, and 128 does not fit in an `i8`.
    let _ = Rational::new(1_i8, 16) / Rational::from_integer(-8_i8);
}

#[test]
#[should_panic(expected = "no canonical form")]
fn a_sum_whose_numerator_is_the_signed_minimum_panics() {
    // -128 fits in an `i8`, and invariant 4 excludes it from a numerator.
    let _ = Rational::from_integer(-127_i8) + Rational::from_integer(-1_i8);
}

#[test]
#[should_panic(expected = "no canonical form")]
fn a_product_whose_numerator_is_the_signed_minimum_panics() {
    let _ = Rational::from_integer(-64_i8) * Rational::from_integer(2_i8);
}

#[test]
fn negation_is_total_because_the_numerator_is_never_the_signed_minimum() {
    // `-T::MIN` is not representable, so construction refuses that one value per width and
    // negation has nothing left to fail on.
    assert_eq!(
        Rational::try_new(i64::MIN, 1),
        None,
        "T::MIN must not reach a numerator"
    );
    assert_eq!(Rational::try_from_integer(i8::MIN), None);

    // Every value that *is* constructible negates, negation is an involution, and the additive
    // inverse law holds at the edge of the range as well as in the middle.
    for n in [i64::MIN + 1, -7, -1, 0, 1, 7, i64::MAX] {
        let r = Rational::new(n, 1);
        assert_eq!(*(-r).numer(), -n, "negation of {n}");
        assert_eq!(-(-r), r, "negation is an involution at {n}");
        assert_eq!(r + (-r), Rational::zero(), "no additive inverse for {n}");
        assert_eq!(r - r, Rational::zero(), "subtraction fails at {n}");
    }

    // The extreme numerator a canonical form can hold, at the narrowest width.
    let r = Rational::new(i8::MIN + 1, 1);
    assert_eq!(*(-r).numer(), i8::MAX);
    // And with a denominator, where reduction has already been through the same edge.
    let r = Rational::new(i64::MIN + 1, 2);
    assert_eq!(*(-r).numer(), i64::MAX);
    assert_eq!(*(-r).denom(), 2);
}

#[test]
fn addition_carries_the_integer_part_instead_of_overflowing_the_numerator() {
    // `MAX/2 + MAX/2` is exactly `MAX`, which fits, while the direct numerator sum `MAX + MAX`
    // does not. Splitting each operand into an integer part and a proper fraction means the large
    // part is carried as an integer and never multiplied back out.
    let half_max = Rational::new(i64::MAX, 2);
    assert_eq!(half_max + half_max, Rational::from_integer(i64::MAX));

    // The same at the narrowest width: 127/2 + 127/2 = 127.
    let half_max_i8 = Rational::new(i8::MAX, 2);
    assert_eq!(half_max_i8 + half_max_i8, Rational::from_integer(i8::MAX));

    // A fractional part that survives the carry: MAX/4 + MAX/4 = MAX/2, numerator MAX.
    let quarter_max = Rational::new(i64::MAX, 4);
    assert_eq!(quarter_max + quarter_max, half_max);

    // Negative operands take the mirrored path through the same carry.
    assert_eq!(
        -half_max + -half_max,
        -Rational::from_integer(i64::MAX),
        "the negative half of the range carries too"
    );

    // Subtraction inherits it, being addition of the negation.
    assert_eq!(half_max - -half_max, Rational::from_integer(i64::MAX));

    // The limit is on the intermediates, not on the answer. Four quarters summed as a tree reach MAX, because no
    // intermediate exceeds it; summed left to right they pass through 3·MAX/4, whose numerator
    // 3·MAX does not fit in an i64 at all. No arrangement of the arithmetic can represent that
    // intermediate — a wider `T` is the only remedy.
    let left = quarter_max + quarter_max;
    let right = quarter_max + quarter_max;
    assert_eq!(left + right, Rational::from_integer(i64::MAX));
}

#[test]
fn addition_matches_exact_arithmetic_computed_in_a_wider_width() {
    // Cross-check against `i128`, which has room for the naive formula an `i32` does not. This also
    // catches a wrong value in release builds, where overflow wraps rather than panics.
    fn gcd(mut a: i128, mut b: i128) -> i128 {
        a = a.abs();
        b = b.abs();
        while b != 0 {
            let r = a % b;
            a = b;
            b = r;
        }
        a
    }

    let nums = [0_i32, 1, -1, 7, -7, i32::MAX, i32::MAX - 1, i32::MIN + 1];
    let dens = [1_i32, 2, 3, 4, 6, 8, 12, 997];
    let (lo, hi) = (i128::from(i32::MIN) + 1, i128::from(i32::MAX));

    for &an in &nums {
        for &ad in &dens {
            for &bn in &nums {
                for &bd in &dens {
                    let a = Rational::new(an, ad);
                    let b = Rational::new(bn, bd);
                    let (a_n, a_d) = (i128::from(*a.numer()), i128::from(*a.denom()));
                    let (b_n, b_d) = (i128::from(*b.numer()), i128::from(*b.denom()));

                    let mut num = a_n * b_d + b_n * a_d;
                    let mut den = a_d * b_d;
                    let g = gcd(num, den);
                    num /= g;
                    den /= g;

                    // Addition promises a correct answer when the answer is representable and the
                    // pieces it is assembled from are — the integer parts it sums, and the
                    // fractional numerator bounded by twice the least common denominator. Both
                    // bounds are documented on `Add`; the cases outside them are what a wider `T`
                    // is for.
                    let int_parts = a_n.div_euclid(a_d) + b_n.div_euclid(b_d);
                    if num < lo || num > hi || den > hi || int_parts < lo || int_parts > hi {
                        continue;
                    }

                    let sum = a + b;
                    assert_eq!(
                        (i128::from(*sum.numer()), i128::from(*sum.denom())),
                        (num, den),
                        "{an}/{ad} + {bn}/{bd}"
                    );
                    assert_eq!(sum, b + a, "addition disagreed with itself commuted");
                }
            }
        }
    }
}
