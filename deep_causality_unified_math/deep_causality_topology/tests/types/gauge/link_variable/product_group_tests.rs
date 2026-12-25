/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Links of product gauge groups are block diagonal, one block per factor.

use deep_causality_algebra::RealField;
use deep_causality_num::{Float106, FromPrimitive};
use deep_causality_num_complex::Complex;
use deep_causality_stats::Xoshiro256;
use deep_causality_topology::{
    GaugeGroup, LinkVariable, RandomField, SU2, SU2_U1, SU3, SU3_SU2_U1, U1,
};
use std::fmt::Debug;

fn c(re: f64, im: f64) -> Complex<f64> {
    Complex::new(re, im)
}

/// The diagonal block of `link` at `start` as a link of the factor `F`.
fn factor<F: GaugeGroup, G: GaugeGroup, R: RealField + Default>(
    link: &LinkVariable<G, Complex<R>, R>,
    start: usize,
) -> LinkVariable<F, Complex<R>, R> {
    let (n, size) = (G::matrix_dim(), F::matrix_dim());
    LinkVariable::try_from_matrix(
        (0..size * size)
            .map(|k| link.as_slice()[(start + k / size) * n + start + k % size])
            .collect(),
    )
    .expect("a block of the size of the factor")
}

/// The largest entry of `link` outside its diagonal blocks, in modulus.
fn outside_the_blocks<G: GaugeGroup>(link: &LinkVariable<G, Complex<f64>, f64>) -> f64 {
    let owner: Vec<usize> = G::block_dims()
        .enumerate()
        .flat_map(|(block, size)| vec![block; size])
        .collect();
    let n = owner.len();
    link.as_slice()
        .iter()
        .enumerate()
        .filter(|(at, _)| owner[at / n] != owner[at % n])
        .map(|(_, z)| z.norm())
        .fold(0.0, f64::max)
}

/// `‖U†U - 1‖`, and `|det U - 1|` for a factor with determinant one.
fn defect<F, R>(link: &LinkVariable<F, Complex<R>, R>) -> R
where
    F: GaugeGroup,
    R: RealField + FromPrimitive + RandomField + Default + Debug,
{
    let minus_one = Complex::new(-R::one(), R::zero());
    let unitarity = link
        .dagger()
        .mul(link)
        .add(&LinkVariable::identity().scale(&minus_one))
        .frobenius_norm_sq()
        .sqrt();
    if F::matrix_dim() == 1 {
        return unitarity;
    }
    let det = link.determinant() + minus_one;
    unitarity + (det.re * det.re + det.im * det.im).sqrt()
}

#[test]
fn test_block_dims_sum_to_the_matrix_dimension() {
    fn check<G: GaugeGroup>(want: &[usize]) {
        assert_eq!(G::block_dims().collect::<Vec<_>>(), want, "{}", G::name());
        assert_eq!(G::block_dims().sum::<usize>(), G::matrix_dim());
    }
    check::<U1>(&[1]);
    check::<SU2>(&[2]);
    check::<SU3>(&[3]);
    check::<SU2_U1>(&[2, 1]);
    check::<SU3_SU2_U1>(&[3, 2, 1]);
}

#[test]
fn test_random_links_of_product_groups_have_one_element_per_factor() {
    let mut rng = Xoshiro256::from_seed(41);
    let mut hypercharge = c(0.0, 0.0);
    const DRAWS: usize = 400;
    for _ in 0..DRAWS {
        let u: LinkVariable<SU2_U1, Complex<f64>, f64> =
            LinkVariable::try_random(&mut rng).expect("a random link");
        assert_eq!(outside_the_blocks(&u), 0.0);
        assert!(defect(&factor::<SU2, _, _>(&u, 0)) < 1e-14);
        assert!(defect(&factor::<U1, _, _>(&u, 2)) < 1e-14);
        hypercharge += u.as_slice()[8] / DRAWS as f64;

        let u: LinkVariable<SU3_SU2_U1, Complex<f64>, f64> =
            LinkVariable::try_random(&mut rng).expect("a random link");
        assert_eq!(outside_the_blocks(&u), 0.0);
        assert!(defect(&factor::<SU3, _, _>(&u, 0)) < 1e-14);
        assert!(defect(&factor::<SU2, _, _>(&u, 3)) < 1e-14);
        assert!(defect(&factor::<U1, _, _>(&u, 5)) < 1e-14);
    }
    // The U(1) phase is free, so its mean vanishes; the standard error is 0.05.
    assert!(hypercharge.norm() < 0.2, "mean U(1) phase {hypercharge}");
}

#[test]
fn test_product_group_projection_reaches_the_working_precision() {
    let mut rng = Xoshiro256::from_seed(42);
    let u: LinkVariable<SU2_U1, Complex<f32>, f32> =
        LinkVariable::try_random(&mut rng).expect("a random link");
    assert!(defect(&factor::<SU2, _, _>(&u, 0)) < 20.0 * f32::EPSILON);
    let u: LinkVariable<SU2_U1, Complex<Float106>, Float106> =
        LinkVariable::try_random(&mut rng).expect("a random link");
    assert!(defect(&factor::<SU2, _, _>(&u, 0)).to_f64() < 1e-29);
}

/// Every block is projected on its own, with its own scale, and entries outside the blocks are
/// dropped. The blocks are `2·1` and `3 e^{iφ}`; the hypercharge keeps its phase.
#[test]
fn test_projection_treats_the_factors_separately() {
    let (sin, cos) = 0.8_f64.sin_cos();
    #[rustfmt::skip]
    let data = vec![
        c(2.0, 0.0), c(0.0, 0.0), c(0.5, 0.1),
        c(0.0, 0.0), c(2.0, 0.0), c(0.3, 0.2),
        c(0.7, 0.0), c(0.0, 0.4), c(3.0 * cos, 3.0 * sin),
    ];
    let m: LinkVariable<SU2_U1, Complex<f64>, f64> =
        LinkVariable::try_from_matrix(data).expect("3x3");
    let u = m.project_sun().expect("invertible blocks");

    let mut want = [c(0.0, 0.0); 9];
    (want[0], want[4], want[8]) = (c(1.0, 0.0), c(1.0, 0.0), c(cos, sin));
    for (at, (got, want)) in u.as_slice().iter().zip(want).enumerate() {
        assert!((*got - want).norm() < 1e-15, "entry {at}: {got}");
    }
}
