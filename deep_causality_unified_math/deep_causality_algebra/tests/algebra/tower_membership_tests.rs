/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Which types each rung of the tower admits, and which it refuses.
//!
//! A refusal is as much a claim as an admission: ℤ is not a field, ℕ is not a ring, 𝔽₂ is not
//! divisible by integers. `implements!` turns a trait bound into a `bool`, so both directions are
//! asserted at run time. The second half withholds one law marker at a time from a local scalar,
//! which shows that every marker is load-bearing for the rungs that name it.

use core::ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Neg, Rem, Sub, SubAssign};
use deep_causality_algebra::{
    AbelianGroup, AddGroup, AddMagma, AddMonoid, AddSemigroup, Additive, Algebra, Annihilating,
    Associative, AssociativeAlgebra, AssociativeDivisionAlgebra, BoundedSemilattice, Combining,
    Commutative, CommutativeMonoid, CommutativeRing, CommutativeSemiring, ConjugateScalar,
    Conjunction, Count, Disjunction, Distributive, DivGroup, DivisibleByIntegers, DivisionAlgebra,
    EuclideanDomain, Field, FiniteField, Group, Idempotent, IntegralDomain, InvMonoid, Invertible,
    Module, MulGroup, MulMagma, MulMonoid, MulSemigroup, Multiplicative, Normed, NormedScalar,
    Prob, Real, RealField, Ring, Scalar, Semiring,
};
use deep_causality_num::{BFloat16, Float106, FromPrimitive, Gf2, Num, One, ToPrimitive, Zero};

/// Supplies `IMPLS = false` to every type; an inherent constant of the same name takes precedence.
trait DoesNotImplement {
    const IMPLS: bool = false;
}

impl<T> DoesNotImplement for T {}

/// Whether a concrete type satisfies a trait bound.
///
/// `Probe<T>` has an inherent `IMPLS = true` only where `T` satisfies the bound. Inherent constants
/// win name resolution, so the blanket `false` above is reached exactly when the bound fails.
macro_rules! implements {
    ($t:ty, $bound:path) => {{
        #[allow(dead_code)]
        struct Probe<T>(core::marker::PhantomData<T>);
        // Unused whenever the answer is `false`.
        #[allow(dead_code)]
        impl<T: $bound> Probe<T> {
            const IMPLS: bool = true;
        }
        <Probe<$t>>::IMPLS
    }};
}

fn assert_admitted(implemented: bool, ty: &str, bound: &str) {
    assert!(implemented, "{ty} must satisfy {bound}");
}

fn assert_refused(implemented: bool, ty: &str, bound: &str) {
    assert!(!implemented, "{ty} must not satisfy {bound}");
}

/// Asserts that a type satisfies every bound in the first list and none in the second.
macro_rules! assert_membership {
    ($t:ty, admits: [$($yes:path),* $(,)?], refuses: [$($no:path),* $(,)?]) => {
        $(assert_admitted(implements!($t, $yes), stringify!($t), stringify!($yes));)*
        $(assert_refused(implements!($t, $no), stringify!($t), stringify!($no));)*
    };
}

// -----------------------------------------------------------------------------
// The shipped scalars
// -----------------------------------------------------------------------------

macro_rules! assert_natural {
    ($($t:ty),*) => {$(
        assert_membership!(
            $t,
            admits: [
                Associative<Additive>, Associative<Multiplicative>,
                Commutative<Additive>, Commutative<Multiplicative>,
                Distributive, Annihilating, AddMonoid, MulMonoid, Semiring, CommutativeSemiring,
            ],
            refuses: [
                AddGroup, Group, AbelianGroup, Ring, CommutativeRing, IntegralDomain,
                EuclideanDomain, Invertible, InvMonoid, MulGroup, Field, Real,
            ]
        );
    )*};
}

#[test]
fn naturals_are_commutative_semirings_and_nothing_above() {
    // ℕ has no additive inverses, so it stops below every rung that contains a group.
    assert_natural!(u8, u16, u32, u64, u128, usize);
}

macro_rules! assert_signed_integer {
    ($($t:ty),*) => {$(
        assert_membership!(
            $t,
            admits: [
                Associative<Additive>, Associative<Multiplicative>,
                Commutative<Additive>, Commutative<Multiplicative>,
                Distributive, Annihilating, AddGroup, Group, AbelianGroup, Semiring,
                CommutativeSemiring, Ring, CommutativeRing, IntegralDomain, EuclideanDomain,
                Module<$t>, Algebra<$t>, AssociativeAlgebra<$t>,
            ],
            refuses: [
                Invertible, InvMonoid, MulGroup, DivGroup, Field, DivisibleByIntegers,
                FiniteField, Real, RealField, Normed, Scalar,
            ]
        );
    )*};
}

#[test]
fn signed_integers_are_euclidean_domains_and_not_fields() {
    // `/` on ℤ truncates, so `Invertible` is withheld and every rung with inverses is closed.
    assert_signed_integer!(i8, i16, i32, i64, i128, isize);
}

macro_rules! assert_real_scalar {
    ($($t:ty),*) => {$(
        assert_membership!(
            $t,
            admits: [
                Associative<Additive>, Associative<Multiplicative>,
                Commutative<Additive>, Commutative<Multiplicative>,
                Distributive, Annihilating, Invertible, AbelianGroup, Semiring,
                CommutativeSemiring, Ring, CommutativeRing, IntegralDomain, InvMonoid, MulGroup,
                DivGroup, Field, DivisibleByIntegers, Real, RealField, Scalar, Normed,
                NormedScalar, ConjugateScalar, Module<$t>, Algebra<$t>, AssociativeAlgebra<$t>,
                DivisionAlgebra<$t>, AssociativeDivisionAlgebra<$t>, FromPrimitive, ToPrimitive,
            ],
            refuses: [FiniteField, EuclideanDomain]
        );
    )*};
}

#[test]
fn real_scalars_carry_the_full_real_tower() {
    assert_real_scalar!(f32, f64, BFloat16, Float106);
}

#[test]
fn gf2_is_a_finite_field_that_cannot_be_halved() {
    // `1 + 1 = 0`, so the integer-division bound is refused although `Field` is reached.
    assert_membership!(
        Gf2,
        admits: [CommutativeRing, IntegralDomain, Invertible, Field, FiniteField],
        refuses: [DivisibleByIntegers, EuclideanDomain, Real, RealField, Normed]
    );
}

#[test]
fn the_aggregation_carriers_split_on_idempotence() {
    // ∧ and ∨ are idempotent; a sum and a product are not, so they are no semilattices.
    assert_membership!(
        Conjunction,
        admits: [CommutativeMonoid, Idempotent<Combining>, BoundedSemilattice],
        refuses: [Associative<Multiplicative>, Commutative<Additive>]
    );
    assert_membership!(
        Disjunction,
        admits: [CommutativeMonoid, Idempotent<Combining>, BoundedSemilattice],
        refuses: [Associative<Multiplicative>, Commutative<Additive>]
    );
    assert_membership!(
        Count,
        admits: [CommutativeMonoid],
        refuses: [Idempotent<Combining>, BoundedSemilattice, Commutative<Additive>]
    );
    assert_membership!(
        Prob,
        admits: [CommutativeMonoid],
        refuses: [Idempotent<Combining>, BoundedSemilattice, Commutative<Multiplicative>]
    );
}

// -----------------------------------------------------------------------------
// One marker withheld at a time
// -----------------------------------------------------------------------------

/// The integer behind a scalar, so one operator body serves both right-hand sides.
trait Raw {
    fn raw(self) -> i64;
}

impl Raw for i64 {
    fn raw(self) -> i64 {
        self
    }
}

/// Declares a newtype over `i64` with every operator the tower uses, an `i64` scalar action, and
/// the listed law markers. The markers are the only difference between two such types.
macro_rules! scalar_with_markers {
    ($name:ident: [$($marker:path),* $(,)?]) => {
        #[derive(Clone, Copy, PartialEq, Debug)]
        struct $name(i64);
        scalar_with_markers!(@binary $name, $name;
            Add add +, Sub sub -, Mul mul *, Div div /, Rem rem %);
        scalar_with_markers!(@binary $name, i64; Mul mul *);
        scalar_with_markers!(@assign $name, $name;
            AddAssign add_assign +=, SubAssign sub_assign -=, MulAssign mul_assign *=,
            DivAssign div_assign /=);
        scalar_with_markers!(@assign $name, i64; MulAssign mul_assign *=);
        impl Raw for $name {
            fn raw(self) -> i64 {
                self.0
            }
        }
        impl Neg for $name {
            type Output = Self;
            fn neg(self) -> Self {
                $name(-self.0)
            }
        }
        impl Zero for $name {
            fn zero() -> Self {
                $name(0)
            }
            fn is_zero(&self) -> bool {
                self.0 == 0
            }
        }
        impl One for $name {
            fn one() -> Self {
                $name(1)
            }
            fn is_one(&self) -> bool {
                self.0 == 1
            }
        }
        impl Num for $name {}
        $(impl $marker for $name {})*
    };
    (@binary $name:ident, $rhs:ty; $($tr:ident $f:ident $op:tt),*) => {$(
        impl $tr<$rhs> for $name {
            type Output = Self;
            fn $f(self, rhs: $rhs) -> Self {
                $name(self.0 $op rhs.raw())
            }
        }
    )*};
    (@assign $name:ident, $rhs:ty; $($tr:ident $f:ident $op:tt),*) => {$(
        impl $tr<$rhs> for $name {
            fn $f(&mut self, rhs: $rhs) {
                self.0 $op rhs.raw();
            }
        }
    )*};
}

scalar_with_markers!(NoPromise: []);
scalar_with_markers!(AllPromises: [
    Associative<Additive>, Commutative<Additive>, Associative<Multiplicative>,
    Commutative<Multiplicative>, Distributive, Annihilating, Invertible,
]);
scalar_with_markers!(NoInvertible: [
    Associative<Additive>, Commutative<Additive>, Associative<Multiplicative>,
    Commutative<Multiplicative>, Distributive, Annihilating,
]);
scalar_with_markers!(NoMulCommutative: [
    Associative<Additive>, Commutative<Additive>, Associative<Multiplicative>,
    Distributive, Annihilating, Invertible,
]);
scalar_with_markers!(NoMulAssociative: [
    Associative<Additive>, Commutative<Additive>, Distributive, Annihilating, Invertible,
]);
scalar_with_markers!(NoDistributive: [
    Associative<Additive>, Commutative<Additive>, Associative<Multiplicative>,
    Commutative<Multiplicative>, Annihilating, Invertible,
]);
scalar_with_markers!(NoAnnihilating: [
    Associative<Additive>, Commutative<Additive>, Associative<Multiplicative>,
    Commutative<Multiplicative>, Distributive, Invertible,
]);
scalar_with_markers!(NoAddCommutative: [
    Associative<Additive>, Associative<Multiplicative>, Commutative<Multiplicative>,
    Distributive, Annihilating, Invertible,
]);
scalar_with_markers!(NoAddAssociative: [
    Commutative<Additive>, Associative<Multiplicative>, Commutative<Multiplicative>,
    Distributive, Annihilating, Invertible,
]);

#[test]
fn operators_alone_earn_no_law() {
    // The type implements `Num` and every operator. Without a promise it is a pair of magmas.
    assert_membership!(
        NoPromise,
        admits: [Num, AddMagma, MulMagma],
        refuses: [
            Associative<Additive>, Associative<Multiplicative>, Commutative<Additive>,
            Commutative<Multiplicative>, Distributive, Annihilating, Invertible, AddSemigroup,
            MulSemigroup, AddMonoid, MulMonoid, AddGroup, AbelianGroup, Semiring, Ring, Field,
            Module<i64>, Algebra<i64>,
        ]
    );
}

#[test]
fn all_promises_reach_field_but_not_the_per_type_assertions() {
    // `Field` is structural. The domain and characteristic rungs are asserted per type, so a new
    // field does not inherit them.
    assert_membership!(
        AllPromises,
        admits: [Field, MulGroup, Ring, CommutativeSemiring, Algebra<i64>, AssociativeAlgebra<i64>],
        refuses: [IntegralDomain, EuclideanDomain, DivisibleByIntegers, FiniteField, Real]
    );
}

#[test]
fn without_invertible_division_does_not_make_a_field() {
    // The position of the dual numbers: `/` exists, but it does not invert every non-zero element.
    assert_membership!(
        NoInvertible,
        admits: [CommutativeRing, CommutativeSemiring, AssociativeAlgebra<i64>],
        refuses: [InvMonoid, MulGroup, DivGroup, Field]
    );
}

#[test]
fn without_multiplicative_commutativity_the_ring_is_not_commutative() {
    // The position of the quaternions: a ring and a multiplicative group, not a field.
    assert_membership!(
        NoMulCommutative,
        admits: [Ring, Semiring, InvMonoid, MulGroup, AssociativeAlgebra<i64>],
        refuses: [CommutativeRing, CommutativeSemiring, Field]
    );
}

#[test]
fn without_multiplicative_associativity_only_the_algebra_remains() {
    // The position of the octonions: an algebra that is neither a ring nor associative.
    assert_membership!(
        NoMulAssociative,
        admits: [AbelianGroup, MulMagma, Module<i64>, Algebra<i64>],
        refuses: [
            MulSemigroup, MulMonoid, InvMonoid, Semiring, Ring, AssociativeAlgebra<i64>, Field,
        ]
    );
}

#[test]
fn without_distributivity_the_two_operations_stay_unrelated() {
    assert_membership!(
        NoDistributive,
        admits: [AbelianGroup, MulMonoid, MulGroup, Module<i64>],
        refuses: [Semiring, Ring, Algebra<i64>, Field]
    );
}

#[test]
fn without_annihilation_there_is_no_semiring_and_no_ring() {
    assert_membership!(
        NoAnnihilating,
        admits: [AbelianGroup, MulMonoid, Distributive, Algebra<i64>],
        refuses: [Semiring, Ring, Field]
    );
}

#[test]
fn without_additive_commutativity_the_group_is_not_abelian() {
    assert_membership!(
        NoAddCommutative,
        admits: [AddGroup, Group, MulMonoid],
        refuses: [AbelianGroup, Semiring, Ring, Module<i64>, Field]
    );
}

#[test]
fn without_additive_associativity_there_is_no_additive_structure() {
    assert_membership!(
        NoAddAssociative,
        admits: [AddMagma, MulMonoid],
        refuses: [AddSemigroup, AddMonoid, AddGroup, AbelianGroup, Semiring, Ring]
    );
}
