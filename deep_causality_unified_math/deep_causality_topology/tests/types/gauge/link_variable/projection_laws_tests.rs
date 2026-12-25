/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Laws of the SU(N) projection: polar decomposition, scale invariance, unitarity to working
//! precision.

use deep_causality_algebra::RealField;
use deep_causality_num::{Float106, FromPrimitive};
use deep_causality_num_complex::Complex;
use deep_causality_stats::Xoshiro256;
use deep_causality_topology::{
    GaugeGroup, LinkVariable, LinkVariableError, RandomField, SO3_1, SU2, SU3, U1,
};
use std::fmt::Debug;

type Link<G> = LinkVariable<G, Complex<f64>, f64>;

/// SU(4) with every default of the trait.
#[derive(Debug, Clone)]
struct SU4;

impl GaugeGroup for SU4 {
    const LIE_ALGEBRA_DIM: usize = 15;
    const IS_ABELIAN: bool = false;

    fn name() -> &'static str {
        "SU(4)"
    }
}

fn c(re: f64, im: f64) -> Complex<f64> {
    Complex::new(re, im)
}

/// Largest entry of `a - b` in modulus.
fn distance<G: GaugeGroup>(a: &Link<G>, b: &Link<G>) -> f64 {
    a.as_slice()
        .iter()
        .zip(b.as_slice())
        .map(|(x, y)| (*x - *y).norm())
        .fold(0.0, f64::max)
}

fn random_link<G: GaugeGroup>(seed: u64) -> Link<G> {
    LinkVariable::try_random(&mut Xoshiro256::from_seed(seed)).expect("a random link")
}

/// The Hermitian positive definite matrix `1 + 9 A†A` of a random `A`.
fn random_positive<G: GaugeGroup>(seed: u64) -> Link<G> {
    let n = G::matrix_dim();
    let mut rng = Xoshiro256::from_seed(seed);
    let a: Link<G> = LinkVariable::try_from_matrix(
        (0..n * n)
            .map(|_| Complex::<f64>::generate_uniform(&mut rng))
            .collect(),
    )
    .expect("n * n entries");
    a.dagger()
        .mul(&a)
        .scale(&c(9.0, 0.0))
        .add(&LinkVariable::identity())
}

/// The polar decomposition `M = U P` is unique for invertible `M`, so projecting `U P` returns `U`
/// for every special unitary `U` and positive definite `P`.
fn assert_recovers_the_unitary_factor<G: GaugeGroup>() {
    for seed in 1..=5 {
        let u = random_link::<G>(seed);
        let p = random_positive::<G>(seed + 100);
        assert!(distance(&p, &LinkVariable::identity()) > 0.1);

        let projected = u.mul(&p).project_sun().expect("an invertible matrix");
        let error = distance(&projected, &u);
        assert!(error < 1e-14, "{} seed {seed}: off by {error}", G::name());
    }
}

#[test]
fn test_projection_recovers_the_unitary_polar_factor() {
    assert_recovers_the_unitary_factor::<U1>();
    assert_recovers_the_unitary_factor::<SU2>();
    assert_recovers_the_unitary_factor::<SU3>();
    assert_recovers_the_unitary_factor::<SU4>();
}

#[test]
fn test_u1_projection_is_z_over_modulus() {
    let m: Link<U1> = LinkVariable::try_from_matrix(vec![c(-3.0, 4.0)]).expect("1x1");
    let u = m.project_sun().expect("non-zero");
    assert!((u.as_slice()[0] - c(-0.6, 0.8)).norm() < 1e-15);
}

/// A common phase is removed for N >= 2: `e^{iφ} U` projects to `U` while `|φ| < π/N`.
#[test]
fn test_projection_divides_out_the_determinant_phase() {
    let u = random_link::<SU3>(7);
    for phase in [-0.9_f64, 0.4, 1.0] {
        let rotated = u.scale(&c(phase.cos(), phase.sin()));
        let projected = rotated.project_sun().expect("unitary input");
        assert!(distance(&projected, &u) < 1e-14, "phase {phase}");
    }
}

/// Projection does not see the scale of its input, down to where the squares of the entries
/// underflow and up to where they overflow.
#[test]
fn test_projection_is_independent_of_scale() {
    let u = random_link::<SU3>(3);
    let m = u.mul(&random_positive::<SU3>(4));
    for scale in [1e-300, 1e-170, 1e-3, 1e3, 1e170, 1e300] {
        let projected = m
            .scale(&c(scale, 0.0))
            .project_sun()
            .expect("an invertible matrix at any scale");
        let error = distance(&projected, &u);
        assert!(error < 1e-14, "scale {scale:e}: off by {error}");
    }
}

/// `‖U†U − 1‖` and `|det U − 1|` of a random link at the precision of `R`.
fn unitarity_defect<G, R>(seed: u64) -> R
where
    G: GaugeGroup,
    R: RealField + FromPrimitive + RandomField + Default + Debug,
{
    let u: LinkVariable<G, Complex<R>, R> =
        LinkVariable::try_random(&mut Xoshiro256::from_seed(seed)).expect("a random link");
    let minus_one = Complex::new(-R::one(), R::zero());
    let defect = u
        .dagger()
        .mul(&u)
        .add(&LinkVariable::identity().scale(&minus_one));
    let det = u.determinant() + minus_one;
    (defect.frobenius_norm_sq() + det.re * det.re + det.im * det.im).sqrt()
}

/// The projection reaches the working precision of its scalar, not a fixed one.
#[test]
fn test_projection_is_unitary_to_working_precision() {
    for seed in 0..20 {
        // Bounds in units of the scalar's epsilon: 1.2e-7, 2.2e-16 and about 1e-32.
        let single: f32 = unitarity_defect::<SU3, f32>(seed);
        assert!(single < 20.0 * f32::EPSILON, "f32 seed {seed}: {single:e}");
        let double: f64 = unitarity_defect::<SU3, f64>(seed);
        assert!(double < 20.0 * f64::EPSILON, "f64 seed {seed}: {double:e}");
        let wide = unitarity_defect::<SU3, Float106>(seed).to_f64();
        assert!(wide < 1e-29, "Float106 seed {seed}: {wide:e}");
    }
}

#[test]
fn test_projection_of_nan_beside_zeros_is_an_error() {
    for nan_at in 0..4 {
        for value in [c(f64::NAN, 0.0), c(0.0, f64::NAN), c(f64::INFINITY, 0.0)] {
            let mut data = vec![c(0.0, 0.0); 4];
            data[nan_at] = value;
            let m: Link<SU2> = LinkVariable::try_from_matrix(data).expect("2x2");
            assert!(
                matches!(m.project_sun(), Err(LinkVariableError::NumericalError(_))),
                "entry {nan_at} = {value}"
            );
        }
    }
}

/// Every entry of a random link takes part: over many draws each has mean zero and
/// `E|U_ij|² = 1/N`, because every row and column is a unit vector and the entries of the drawn
/// matrix are exchangeable.
#[test]
fn test_random_links_spread_over_every_entry() {
    const DRAWS: usize = 4000;
    let mut rng = Xoshiro256::from_seed(21);
    let mut mean = [c(0.0, 0.0); 9];
    let mut square = [0.0_f64; 9];
    for _ in 0..DRAWS {
        let u: Link<SU3> = LinkVariable::try_random(&mut rng).expect("a random link");
        for (k, z) in u.as_slice().iter().enumerate() {
            mean[k] += *z / DRAWS as f64;
            square[k] += z.norm().powi(2) / DRAWS as f64;
        }
    }
    // The standard error is about 0.009 for the mean and 0.004 for the square.
    for k in 0..9 {
        assert!(mean[k].norm() < 0.05, "entry {k}: mean {}", mean[k]);
        assert!(
            (square[k] - 1.0 / 3.0).abs() < 0.02,
            "entry {k}: {}",
            square[k]
        );
    }
}

/// The determinant by expansion along the first row, in integers.
fn integer_determinant(m: &[i64], n: usize) -> i64 {
    if n == 1 {
        return m[0];
    }
    (0..n)
        .map(|c| {
            let minor: Vec<i64> = (n..n * n).filter(|k| k % n != c).map(|k| m[k]).collect();
            let sign = if c % 2 == 0 { 1 } else { -1 };
            sign * m[c] * integer_determinant(&minor, n - 1)
        })
        .sum()
}

fn integer_link<G: GaugeGroup>(m: &[i64]) -> Link<G> {
    LinkVariable::try_from_matrix(m.iter().map(|&x| c(x as f64, 0.0)).collect()).expect("n * n")
}

/// The closed forms for `N <= 3` take no quotient, so they are exact on small integers.
#[test]
fn test_determinant_is_exact_on_integers_up_to_three() {
    for k in 0..200_i64 {
        let m: Vec<i64> = (1..=9).map(|j| (k * j * j + 3 * j + k) % 11 - 5).collect();
        let want = integer_determinant(&m[..4], 2) as f64;
        assert_eq!(integer_link::<SU2>(&m[..4]).determinant(), c(want, 0.0));
        let want = integer_determinant(&m, 3) as f64;
        assert_eq!(integer_link::<SU3>(&m).determinant(), c(want, 0.0));
    }
}

/// Elimination at `N = 4` picks a non-zero pivot in every column, wherever it stands.
#[test]
fn test_determinant_of_sparse_four_by_four_matrices() {
    let diagonal = [2, 0, 0, 0, 0, 3, 0, 0, 0, 0, 5, 0, 0, 0, 0, 7];
    let cycle = [0, 2, 0, 0, 0, 0, 3, 0, 0, 0, 0, 5, 7, 0, 0, 0];
    let mixed = [0, 2, 1, 0, 4, 0, 0, 1, 0, 1, 0, 0, 0, 0, 2, 8];
    for m in [diagonal, cycle, mixed] {
        let want = integer_determinant(&m, 4) as f64;
        assert!(want != 0.0);
        let got = integer_link::<SO3_1>(&m).determinant();
        assert!((got - c(want, 0.0)).norm() < 1e-13, "{got} against {want}");
    }
}
