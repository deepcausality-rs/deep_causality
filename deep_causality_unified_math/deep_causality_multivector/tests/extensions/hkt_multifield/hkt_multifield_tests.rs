/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_haft::{CoMonad, Functor, Pure};
use deep_causality_multivector::{
    CausalMultiField, CausalMultiFieldWitness, CausalMultiVector, Metric,
};
use deep_causality_tensor::Tensor;

type W = CausalMultiFieldWitness<f64>;

/// Multivectors with every coefficient set to an integer in `-9..=9`, so all arithmetic is exact.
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

/// Two fields with unequal grid extents and spacings: one with a 4 x 4 matrix per cell, one with
/// a single coefficient per cell.
fn fields() -> [CausalMultiField<f64>; 2] {
    [(3, [2, 1, 3]), (0, [3, 2, 1])].map(|(n, shape)| {
        let mvs = random_mvs(41, 6, Metric::Euclidean(n));
        CausalMultiField::from_coefficients(&mvs, shape, [0.5, 0.25, 2.0]).unwrap()
    })
}

/// `field` with every cell matrix transposed through the strides of its tensor.
fn transposed(field: &CausalMultiField<f64>) -> CausalMultiField<f64> {
    let data = field
        .data()
        .permute_axes(&[0, 1, 2, 4, 3])
        .expect("five axes");
    CausalMultiField::from((data, field.metric(), *field.dx(), *field.shape()))
}

#[test]
fn test_witness_is_zero_sized() {
    assert_eq!(size_of_val(&W::new()), 0);
}

// =============================================================================
// Functor
// =============================================================================

#[test]
fn test_functor_identity() {
    for w in fields() {
        assert_eq!(W::fmap(w.clone(), |x: f64| x), w);
        assert_eq!(W::fmap(transposed(&w), |x: f64| x), transposed(&w));
    }
}

#[test]
fn test_functor_composition() {
    let f = |x: f64| x + 1.0;
    let g = |x: f64| x * x;
    for w in fields() {
        assert_eq!(
            W::fmap(W::fmap(w.clone(), f), g),
            W::fmap(w, move |x| g(f(x)))
        );
    }
}

#[test]
fn test_fmap_changes_the_coefficient_type_and_keeps_the_grid() {
    let [w, _] = fields();
    let mapped = W::fmap(w.clone(), |x: f64| x as i32);

    let expected: Vec<i32> = w.data().as_slice().iter().map(|&x| x as i32).collect();
    assert_eq!(mapped.data().as_slice(), expected);
    assert_eq!(mapped.data().shape(), w.data().shape());
    assert_eq!(mapped.dx(), w.dx());
    assert_eq!(mapped.shape(), w.shape());
    assert_eq!(mapped.metric(), w.metric());
}

// =============================================================================
// Pure
// =============================================================================

#[test]
fn test_pure_lifts_into_a_single_cell() {
    let val = 42.0f32;
    let field = CausalMultiFieldWitness::<f32>::pure(val);

    // The defining property: `pure` is handed one value and `A` has no `Clone`, so the
    // context it builds must hold exactly one coefficient. Asserted as a count, not as a
    // loop over the slice, which would pass vacuously on an empty field.
    assert_eq!(
        field.data().as_slice().len(),
        1,
        "pure must build exactly one cell; more would require duplicating the value"
    );
    assert_eq!(field.data().as_slice()[0], val);

    // The minimal algebra, Cl(0,0,0), is what makes the cell count 1.
    assert_eq!(field.metric().dimension(), 0);
    assert_eq!(field.matrix_dim(), 1);
    assert_eq!(field.shape(), &[1, 1, 1]);
    assert_eq!(field.num_cells(), 1);
}

#[test]
fn test_comonad_left_counit_on_pure() {
    // extract(pure(a)) == a. An independent oracle: it names no internal shape, only the
    // comonad/pure agreement that any lawful pair must satisfy.
    for val in [0.0f32, 42.0, -7.5, f32::MIN_POSITIVE] {
        let field = CausalMultiFieldWitness::<f32>::pure(val);
        assert_eq!(CausalMultiFieldWitness::<f32>::extract(&field), val);
    }
}

#[test]
fn test_fmap_after_pure_is_pure_of_the_image() {
    assert_eq!(W::fmap(W::pure(3.0), |x: f64| x * 7.0), W::pure(21.0));
}

// =============================================================================
// CoMonad
// =============================================================================

/// A function of a whole focus that depends on the position of its coefficients.
fn observe(w: &CausalMultiField<f64>) -> f64 {
    let cells = w.data().as_slice();
    2.0 * cells[0] - cells[1] + 3.0 * cells[cells.len() - 1]
}

/// A second such function, sensitive to other positions.
fn observe_again(w: &CausalMultiField<f64>) -> f64 {
    let cells = w.data().as_slice();
    cells[0] + 5.0 * cells[2]
}

#[test]
fn test_comonad_extract_reads_the_first_coefficient() {
    let w = CausalMultiField::<f32>::ones(
        [1, 1, 1],
        Metric::from_signature(2, 0, 0),
        [0.1f32, 0.2, 0.4],
    )
    .unwrap();
    assert_eq!(w.data().as_slice(), &[1.0f32, 0.0, 0.0, 1.0]);
    assert_eq!(CausalMultiFieldWitness::<f32>::extract(&w), 1.0f32);
}

#[test]
#[should_panic(expected = "no coefficients")]
fn test_comonad_extract_of_an_empty_grid_panics() {
    W::extract(&CausalMultiField::zeros([0, 1, 1], Metric::Euclidean(2), [1.0; 3]).unwrap());
}

#[test]
fn test_comonad_extend_extract_is_the_identity() {
    for w in fields() {
        assert_eq!(W::extend(&w, W::extract::<f64>), w);
        assert_eq!(
            W::extend(&transposed(&w), W::extract::<f64>),
            transposed(&w)
        );
    }
}

#[test]
fn test_comonad_extract_after_extend_is_the_function() {
    for w in fields() {
        assert_eq!(W::extract(&W::extend(&w, observe)), observe(&w));
    }
}

#[test]
fn test_comonad_extend_is_associative() {
    // extend(extend(w, f), g) == extend(w, |x| g(extend(x, f)))
    for w in fields() {
        assert_eq!(
            W::extend(&W::extend(&w, observe), observe_again),
            W::extend(&w, |x: &CausalMultiField<f64>| observe_again(&W::extend(
                x, observe
            )))
        );
    }
}

#[test]
fn test_comonad_focus_keeps_the_grid() {
    let [w, _] = fields();
    let on_grid = W::extend(&w, |focus: &CausalMultiField<f64>| {
        focus.dx() == w.dx() && focus.shape() == w.shape() && focus.metric() == w.metric()
    });
    assert!(on_grid.data().as_slice().iter().all(|&same| same));
}
