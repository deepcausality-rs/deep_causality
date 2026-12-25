/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The differential operators on the form stored in a cubical manifold: each one reads the slab of
//! its grade, and the Hodge star is the clipped dual-to-primal volume ratio.

use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{ChainComplex, CubicalReggeGeometry, LatticeComplex, Manifold};

const LENGTHS: [f64; 3] = [0.5, 1.7, 0.9];

/// A 3D lattice, walled along `y`, whose stored forms are the squares of the slab index.
fn ramp_manifold() -> Manifold<LatticeComplex<3, f64>, f64> {
    let lattice = LatticeComplex::<3, f64>::new([3, 4, 5], [true, false, true]);
    let total: usize = (0..=3).map(|k| lattice.num_cells(k)).sum();
    let data = (0..total).map(|i| (i * i) as f64).collect();
    let tensor = CausalTensor::new(data, vec![total]).expect("lengths agree");
    let metric = CubicalReggeGeometry::per_axis(LENGTHS);
    Manifold::from_cubical_with_metric(lattice, tensor, metric, 0)
}

fn slab(m: &Manifold<LatticeComplex<3, f64>, f64>, k: usize) -> Vec<f64> {
    let offset: usize = (0..k).map(|j| m.complex().num_cells(j)).sum();
    (offset..offset + m.complex().num_cells(k))
        .map(|i| (i * i) as f64)
        .collect()
}

#[test]
fn stored_form_operators_read_the_slab_of_their_grade() {
    let m = ramp_manifold();
    for k in 0..=3 {
        let form = slab(&m, k);
        assert_eq!(m.hodge_star(k), m.hodge_star_of(&form, k), "star, k = {k}");
        assert_eq!(
            m.laplacian(k),
            m.laplacian_of(&form, k),
            "laplacian, k = {k}"
        );
        assert_eq!(
            m.exterior_derivative(k),
            m.exterior_derivative_of(&form, k),
            "d, k = {k}"
        );
        assert_eq!(
            m.codifferential(k),
            m.codifferential_of(&form, k),
            "delta, k = {k}"
        );
        assert!(m.laplacian(k).as_slice().iter().any(|x| x.abs() > 1.0));
    }
}

/// `⋆` multiplies by the product of the lengths across the cell over the product of the lengths
/// along it, halved for a dual cell cut by a wall.
#[test]
fn hodge_star_is_the_clipped_volume_ratio() {
    let m = ramp_manifold();
    for k in 0..=3 {
        let star = m.hodge_star(k);
        let form = slab(&m, k);
        assert_eq!(star.len(), form.len());
        for (i, cell) in m.complex().iter_cells(k).enumerate() {
            let mut ratio = 1.0;
            for (axis, h) in LENGTHS.iter().enumerate() {
                if cell.orientation() & (1 << axis) != 0 {
                    ratio /= h;
                } else {
                    ratio *= h;
                }
            }
            let across_y = cell.orientation() & 0b010 == 0;
            if across_y && [0, 3].contains(&cell.position()[1]) {
                ratio *= 0.5;
            }
            let expected = form[i] * ratio;
            assert!(
                (star.as_slice()[i] - expected).abs() <= 1e-14 * expected.abs(),
                "k = {k}, cell {i}: {} vs {expected}",
                star.as_slice()[i]
            );
        }
    }
}
