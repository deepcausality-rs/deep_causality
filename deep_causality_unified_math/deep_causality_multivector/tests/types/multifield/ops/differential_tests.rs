/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for the differential operators of `CausalMultiField`.
//!
//! Grid cell `[ix, iy, iz]` is stored row-major with `iz` fastest. Spacings are powers of two and
//! field values are small integers, so the central differences are exact unless a test says
//! otherwise.

use deep_causality_metric::Metric;
use deep_causality_multivector::{Axis, CausalMultiField, CausalMultiVector};
use deep_causality_tensor::{CausalTensor, Tensor};

const AXES: [Axis; 3] = [Axis::X, Axis::Y, Axis::Z];
const SHAPE: [usize; 3] = [4, 5, 3];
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

/// Every grid index in storage order.
fn cells(shape: [usize; 3]) -> impl Iterator<Item = [usize; 3]> {
    (0..shape[0] * shape[1] * shape[2]).map(move |n| {
        [
            n / (shape[1] * shape[2]),
            n / shape[2] % shape[1],
            n % shape[2],
        ]
    })
}

/// Samples `f` at the physical position of every cell.
fn sample(
    shape: [usize; 3],
    dx: [f64; 3],
    f: impl Fn([f64; 3]) -> CausalMultiVector<f64>,
) -> CausalMultiField<f64> {
    let mvs: Vec<_> = cells(shape)
        .map(|c| f([0, 1, 2].map(|a| c[a] as f64 * dx[a])))
        .collect();
    CausalMultiField::from_coefficients(&mvs, shape, dx).unwrap()
}

fn is_interior(shape: [usize; 3], cell: [usize; 3], axis: usize) -> bool {
    cell[axis] >= 1 && cell[axis] + 1 < shape[axis]
}

/// The coefficients of a tensor laid out like the data of `like`.
fn coefficients(
    tensor: CausalTensor<f64>,
    like: &CausalMultiField<f64>,
) -> Vec<CausalMultiVector<f64>> {
    CausalMultiField::from((tensor, like.metric(), *like.dx(), *like.shape())).to_coefficients()
}

fn basis_vector(i: usize, metric: Metric) -> CausalMultiVector<f64> {
    let data = (0..1 << metric.dimension()).map(|k| if k == 1 << i { 1.0 } else { 0.0 });
    CausalMultiVector::new(data.collect(), metric).expect("2^n coefficients")
}

// =============================================================================
// Axis
// =============================================================================

#[test]
fn test_axis_indices() {
    assert_eq!(AXES.map(|axis| axis as usize), [0, 1, 2]);
}

// =============================================================================
// partial_derivative()
// =============================================================================

#[test]
fn test_partial_derivative_is_exact_on_quadratics() {
    // f = 3x² - 2y² + z² + 4xy - yz + 5x: the central difference has no error below degree 3.
    let metric = Metric::Euclidean(2);
    let shape = [4, 5, 6];
    let f = |[x, y, z]: [f64; 3]| 3.0 * x * x - 2.0 * y * y + z * z + 4.0 * x * y - y * z + 5.0 * x;
    let field = sample(shape, DX, |p| CausalMultiVector::scalar(f(p), metric));

    for axis in AXES {
        let a = axis as usize;
        let derivative = coefficients(field.partial_derivative(axis), &field);
        for (cell, actual) in cells(shape).zip(derivative) {
            let [x, y, z] = [0, 1, 2].map(|a| cell[a] as f64 * DX[a]);
            let exact = [6.0 * x + 4.0 * y + 5.0, -4.0 * y + 4.0 * x - z, 2.0 * z - y][a];
            let expected = if is_interior(shape, cell, a) {
                exact
            } else {
                0.0
            };
            assert_eq!(
                actual,
                CausalMultiVector::scalar(expected, metric),
                "{axis:?} at {cell:?}"
            );
        }
    }
}

#[test]
fn test_partial_derivative_is_zero_on_axes_shorter_than_three_cells() {
    let metric = Metric::Euclidean(2);
    for extent in [1, 2] {
        for axis in AXES {
            let mut shape = [3, 3, 3];
            shape[axis as usize] = extent;
            let mvs = random_mvs(7, 9 * extent, metric);
            let field = CausalMultiField::from_coefficients(&mvs, shape, DX).unwrap();
            for other in AXES {
                let derivative = field.partial_derivative(other);
                assert_eq!(derivative.shape(), field.data().shape());
                assert_eq!(
                    derivative.as_slice().iter().all(|&x| x == 0.0),
                    other == axis,
                    "derivative along {other:?} with {axis:?} of extent {extent}"
                );
            }
        }
    }
}

#[test]
fn test_partial_derivative_converges_with_second_order() {
    // d/dx sin(x) at x = 1 on a three-cell axis centred there. Halving the step divides the
    // error by 4 up to a relative O(h²) term, which is below 1e-3 at h = 1/16.
    let metric = Metric::Euclidean(1);
    for axis in AXES {
        let a = axis as usize;
        let error = |h: f64| {
            let mut shape = [1, 1, 1];
            shape[a] = 3;
            let mut dx = [7.0; 3];
            dx[a] = h;
            let mvs: Vec<_> = [1.0 - h, 1.0, 1.0 + h]
                .map(|x: f64| CausalMultiVector::scalar(x.sin(), metric))
                .to_vec();
            let field = CausalMultiField::from_coefficients(&mvs, shape, dx).unwrap();
            let derivative = coefficients(field.partial_derivative(axis), &field);
            derivative[1].data()[0] - 1.0_f64.cos()
        };
        let ratio = error(1.0 / 16.0) / error(1.0 / 32.0);
        assert!((ratio - 4.0).abs() < 1e-3, "{axis:?}: ratio {ratio}");
    }
}

#[test]
fn test_partial_derivative_reads_a_permuted_tensor_in_shape_order() {
    // The transpose of every cell matrix commutes with a derivative along the grid.
    let field =
        CausalMultiField::from_coefficients(&random_mvs(7, 60, Metric::Euclidean(3)), SHAPE, DX)
            .unwrap();
    let transpose = |t: &CausalTensor<f64>| t.permute_axes(&[0, 1, 2, 4, 3]).expect("five axes");
    let transposed = CausalMultiField::from((transpose(field.data()), field.metric(), DX, SHAPE));

    for axis in AXES {
        assert_eq!(
            transposed.partial_derivative(axis),
            transpose(&field.partial_derivative(axis)),
            "{axis:?}"
        );
    }
}

// =============================================================================
// gradient(), divergence(), curl()
// =============================================================================

#[test]
fn test_gradient_of_a_linear_multivector_field() {
    // F = x_0 G_0 + x_1 G_1 + x_2 G_2 with multi-grade G_i has ∇F = Σ_i e_i G_i. An algebra of
    // dimension n carries the first n axes, and a cell on the boundary of an axis loses that term.
    for n in 1..=3 {
        let metric = Metric::Euclidean(n);
        let slopes = random_mvs(13, 3, metric);
        let field = sample(SHAPE, DX, |x| {
            &(&(&slopes[0] * x[0]) + &(&slopes[1] * x[1])) + &(&slopes[2] * x[2])
        });

        let gradient = field.gradient();
        let (divergence, curl) = (field.divergence(), field.curl());

        let expected: Vec<_> = cells(SHAPE)
            .map(|cell| {
                (0..n)
                    .filter(|&i| is_interior(SHAPE, cell, i))
                    .map(|i| &basis_vector(i, metric) * &slopes[i])
                    .fold(CausalMultiVector::scalar(0.0, metric), |a, b| a + b)
            })
            .collect();
        let grade = |k: u32| -> Vec<_> {
            let part = |mv: &CausalMultiVector<f64>| {
                let data = mv.data().iter().enumerate();
                let data = data.map(|(i, &x)| if i.count_ones() == k { x } else { 0.0 });
                CausalMultiVector::new(data.collect(), metric).expect("2^n coefficients")
            };
            expected.iter().map(part).collect()
        };
        assert_eq!(gradient.to_coefficients(), expected, "gradient, n = {n}");
        assert_eq!(
            divergence.to_coefficients(),
            grade(0),
            "divergence, n = {n}"
        );
        assert_eq!(curl.to_coefficients(), grade(2), "curl, n = {n}");
        for result in [&gradient, &divergence, &curl] {
            assert_eq!(result.metric(), metric);
            assert_eq!(result.dx(), &DX);
            assert_eq!(result.shape(), &SHAPE);
        }
    }
}

#[test]
fn test_divergence_and_curl_of_a_vector_field() {
    // F = (2x + 3y - z, 5x - 4y + 7z, 6x + y + 8z)
    // div F = 2 - 4 + 8 = 6
    // curl F = (5 - 3) e12 + (6 + 1) e13 + (1 - 7) e23
    let metric = Metric::Euclidean(3);
    let mv = |data: [f64; 8]| CausalMultiVector::new(data.to_vec(), metric).expect("2^3");
    let field = sample([3, 3, 3], DX, |[x, y, z]| {
        let f = [
            2.0 * x + 3.0 * y - z,
            5.0 * x - 4.0 * y + 7.0 * z,
            6.0 * x + y + 8.0 * z,
        ];
        mv([0.0, f[0], f[1], 0.0, f[2], 0.0, 0.0, 0.0])
    });

    let centre = 13;
    assert_eq!(
        field.divergence().to_coefficients()[centre],
        mv([6.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0])
    );
    assert_eq!(
        field.curl().to_coefficients()[centre],
        mv([0.0, 0.0, 0.0, 2.0, 0.0, 7.0, -6.0, 0.0])
    );
}

#[test]
fn test_curl_of_a_scalar_gradient_vanishes() {
    // ∇ ∧ ∇φ = 0 two cells away from the boundary, where both stencils are complete. φ is an
    // arbitrary integer grid function, so the identity rests on commuting differences alone.
    let metric = Metric::Euclidean(3);
    let shape = [5, 6, 7];
    let phi: Vec<_> = random_mvs(3, 210, metric)
        .iter()
        .map(|mv| CausalMultiVector::scalar(mv.data()[0], metric))
        .collect();
    let gradient = CausalMultiField::from_coefficients(&phi, shape, DX)
        .unwrap()
        .gradient();
    let curl = gradient.curl().to_coefficients();

    let zero = CausalMultiVector::scalar(0.0, metric);
    let gradient = gradient.to_coefficients();
    let mut checked = 0;
    for (n, cell) in cells(shape).enumerate() {
        if (0..3).all(|a| cell[a] >= 2 && cell[a] + 2 < shape[a]) {
            assert_ne!(gradient[n], zero, "∇φ at {cell:?}");
            assert_eq!(curl[n], zero, "∇ ∧ ∇φ at {cell:?}");
            checked += 1;
        }
    }
    assert_eq!(checked, 6);
}

/// `Cl(0)` has no generator, so the sum `Σ γᵢ ∂ᵢF` is empty.
#[test]
fn test_gradient_in_cl0_is_zero() {
    let metric = Metric::Euclidean(0);
    let field = sample(SHAPE, DX, |[x, y, z]| {
        CausalMultiVector::new(vec![x + 2.0 * y + 3.0 * z], metric).unwrap()
    });
    assert!(field.partial_derivative(Axis::X).as_slice().contains(&1.0));
    let zero = CausalMultiField::zeros(SHAPE, metric, DX).unwrap();
    assert_eq!(field.gradient(), zero);
    assert_eq!(field.divergence(), zero);
}
