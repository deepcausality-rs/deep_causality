/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for grade projection: `grade_project` and the named parts.

use deep_causality_metric::Metric;
use deep_causality_multivector::{CausalMultiField, CausalMultiVector};

const SHAPE: [usize; 3] = [2, 1, 3];
const DX: [f64; 3] = [0.5, 0.25, 2.0];

/// Multivectors with every coefficient set to an integer in `-9..=9`, so sums, products and the
/// division by the power-of-two matrix dimension are exact.
fn random_mvs(seed: u64, count: usize, metric: Metric) -> Vec<CausalMultiVector<f64>> {
    let mut state = seed;
    let mut next = || {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((state >> 33) % 19) as f64 - 9.0
    };
    (0..count)
        .map(|_| {
            let data = (0..1 << metric.dimension()).map(|_| next()).collect();
            CausalMultiVector::new(data, metric).expect("2^n coefficients")
        })
        .collect()
}

fn field(mvs: &[CausalMultiVector<f64>]) -> CausalMultiField<f64> {
    CausalMultiField::from_coefficients(mvs, SHAPE, DX).unwrap()
}

/// Keeps the coefficients of the given blades and clears the others.
fn keep(mvs: &[CausalMultiVector<f64>], blades: &[usize]) -> Vec<CausalMultiVector<f64>> {
    mvs.iter()
        .map(|mv| {
            let data = mv.data().iter().enumerate();
            let data = data.map(|(i, &x)| if blades.contains(&i) { x } else { 0.0 });
            CausalMultiVector::new(data.collect(), mv.metric()).expect("2^n coefficients")
        })
        .collect()
}

/// Compares every coefficient and the geometry.
fn assert_field(actual: &CausalMultiField<f64>, expected: &[CausalMultiVector<f64>]) {
    assert_eq!(actual.to_coefficients(), expected);
    assert_eq!(actual.shape(), &SHAPE);
    assert_eq!(actual.dx(), &DX);
    assert_eq!(actual.metric(), expected[0].metric());
}

#[test]
fn test_grade_project_keeps_the_blades_of_one_grade() {
    // Blade indices by grade; the last entry is the empty grade above the dimension.
    let grades: [&[&[usize]]; 4] = [
        &[&[0], &[]],
        &[&[0], &[1], &[]],
        &[&[0], &[1, 2], &[3], &[]],
        &[&[0], &[1, 2, 4], &[3, 5, 6], &[7], &[]],
    ];
    for (n, blades_by_grade) in grades.into_iter().enumerate() {
        let mvs = random_mvs(17, 6, Metric::Euclidean(n));
        for (k, blades) in blades_by_grade.iter().enumerate() {
            assert_field(&field(&mvs).grade_project(k), &keep(&mvs, blades));
        }
    }
}

#[test]
fn test_named_parts_of_cl3() {
    let mvs = random_mvs(17, 6, Metric::Euclidean(3));
    let field = field(&mvs);

    assert_field(&field.scalar_part(), &keep(&mvs, &[0]));
    assert_field(&field.vector_part(), &keep(&mvs, &[1, 2, 4]));
    assert_field(&field.bivector_part(), &keep(&mvs, &[3, 5, 6]));
    assert_field(&field.trivector_part(), &keep(&mvs, &[7]));
}

#[test]
fn test_pseudoscalar_part_is_the_grade_of_the_dimension() {
    for (n, blade) in [(0, 0), (1, 1), (2, 3), (3, 7)] {
        let mvs = random_mvs(17, 6, Metric::Euclidean(n));
        assert_field(&field(&mvs).pseudoscalar_part(), &keep(&mvs, &[blade]));
    }
}

#[test]
fn test_grade_parts_sum_to_the_field() {
    let field = field(&random_mvs(17, 6, Metric::Euclidean(3)));
    let sum =
        field.scalar_part() + field.vector_part() + field.bivector_part() + field.trivector_part();
    assert_eq!(sum, field);
}
