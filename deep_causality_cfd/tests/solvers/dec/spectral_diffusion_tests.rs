/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for the opt-in spectral viscous term: rounding-level agreement
//! with the operator path on tori (including anisotropic spacings), the
//! periodic-only construction boundary, and march-level equivalence (the
//! gate any future default-on must pass — states agreeing at rounding
//! imply identical convergence tables).

use deep_causality_cfd::{DecNsRate, DecNsSolver, VelocityOneForm};
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    ChainComplex, CubicalReggeGeometry, CutCellRegistry, LatticeComplex, Manifold, Primitive,
};

const NU: f64 = 0.05;

fn manifold_with_metric<const D: usize>(
    lattice: LatticeComplex<D, f64>,
    metric: CubicalReggeGeometry<D, f64>,
) -> Manifold<LatticeComplex<D, f64>, f64> {
    let total: usize = (0..=D).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    Manifold::from_cubical_with_metric(lattice, data, metric, 0)
}

fn random_cochain(len: usize, seed: u64) -> Vec<f64> {
    let mut state = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    (0..len)
        .map(|_| {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let unit = (state >> 11) as f64 / (1u64 << 53) as f64;
            2.0 * unit - 1.0
        })
        .collect()
}

/// The spectral and operator viscous evaluations must agree at rounding
/// level (scaled by the operator's `h⁻²` magnitudes).
fn assert_spectral_matches_operator<const D: usize>(
    manifold: &Manifold<LatticeComplex<D, f64>, f64>,
    seed: u64,
) {
    let n1 = manifold.complex().num_cells(1);
    let u_raw = random_cochain(n1, seed);
    let u = VelocityOneForm::new(CausalTensor::new(u_raw, vec![n1]).unwrap(), manifold).unwrap();

    let operator = DecNsRate::new(manifold, NU, None).unwrap();
    let spectral = DecNsRate::new(manifold, NU, None)
        .unwrap()
        .with_spectral_diffusion()
        .unwrap();

    let a = operator.eval_unprojected(&u);
    let b = spectral.eval_unprojected(&u);
    for (i, (x, y)) in a
        .as_tensor()
        .as_slice()
        .iter()
        .zip(b.as_tensor().as_slice().iter())
        .enumerate()
    {
        assert!(
            (x - y).abs() < 1e-10,
            "edge {i}: operator {x} vs spectral {y}"
        );
    }
}

#[test]
fn spectral_matches_operator_2d_unit_torus() {
    let m = manifold_with_metric(
        LatticeComplex::<2, f64>::square_torus(8),
        CubicalReggeGeometry::unit(),
    );
    assert_spectral_matches_operator(&m, 71);
}

#[test]
fn spectral_matches_operator_2d_anisotropic() {
    let m = manifold_with_metric(
        LatticeComplex::<2, f64>::new([4, 6], [true, true]),
        CubicalReggeGeometry::per_axis([0.5, 0.25]),
    );
    assert_spectral_matches_operator(&m, 73);
}

#[test]
fn spectral_matches_operator_3d_uniform() {
    let m = manifold_with_metric(
        LatticeComplex::<3, f64>::cubic_torus(4),
        CubicalReggeGeometry::uniform(0.5),
    );
    assert_spectral_matches_operator(&m, 79);
}

/// The shear wave `u_y = sin(2πx/n)` decays at `ν (2 sin(π/n))²`. In single precision the rate of
/// this longest wave holds to rounding.
#[test]
fn spectral_decay_rate_of_the_longest_wave_in_single_precision() {
    let n = 256usize;
    let lattice = LatticeComplex::<2, f32>::new([n, 4], [true, true]);
    let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0f32; total], vec![total]).unwrap();
    let m = Manifold::from_cubical_with_metric(lattice, data, CubicalReggeGeometry::unit(), 0);

    let wave: Vec<f32> = m
        .complex()
        .iter_cells(1)
        .map(|edge| match edge.orientation() {
            0b10 => (std::f64::consts::TAU * edge.position()[0] as f64 / n as f64).sin() as f32,
            _ => 0.0,
        })
        .collect();
    let u = CausalTensor::new(wave.clone(), vec![wave.len()]).unwrap();
    let u = VelocityOneForm::new(u, &m).unwrap();
    let nu = 0.5f32;
    let rate = DecNsRate::new(&m, nu, None)
        .unwrap()
        .with_spectral_diffusion()
        .unwrap()
        .eval_unprojected(&u);

    let dot = |a: &[f32], b: &[f32]| -> f64 {
        a.iter()
            .zip(b)
            .map(|(x, y)| f64::from(*x) * f64::from(*y))
            .sum()
    };
    let decay = -dot(rate.as_tensor().as_slice(), &wave) / dot(&wave, &wave);
    let exact = f64::from(nu) * (2.0 * (std::f64::consts::PI / n as f64).sin()).powi(2);
    assert!(
        (decay / exact - 1.0).abs() < 2e-6,
        "decay rate {decay:e}, exact {exact:e}"
    );
}

#[test]
fn spectral_construction_rejects_mixed_periodicity() {
    let m = manifold_with_metric(
        LatticeComplex::<2, f64>::new([8, 8], [true, false]),
        CubicalReggeGeometry::unit(),
    );
    let err = DecNsRate::new(&m, NU, None)
        .unwrap()
        .with_spectral_diffusion()
        .unwrap_err();
    assert!(format!("{err}").contains("periodic"), "{err}");
}

/// The Fourier modes diagonalize the Laplacian of the uncut torus only, so a metric that carries
/// an immersed body is refused.
#[test]
fn spectral_construction_rejects_cut_cells() {
    let lattice = LatticeComplex::<2, f64>::square_torus(8);
    let metric = CubicalReggeGeometry::<2, f64>::uniform(1.0);
    let disk = Primitive::ball([4.0, 4.0], 1.5);
    let registry = CutCellRegistry::from_primitive(&lattice, &metric, &disk).unwrap();
    let manifold = manifold_with_metric(lattice, metric.with_cut_cells(registry));

    let err = DecNsRate::new(&manifold, NU, None)
        .unwrap()
        .with_spectral_diffusion()
        .unwrap_err();
    assert!(err.to_string().contains("without cut cells"), "got: {err}");
}

/// A fully periodic torus whose metric is a *per-edge* geometry has no
/// per-axis Euclidean spacings, so the spectral construction rejects it
/// with a `TopologyError` mentioning the required spacings.
#[test]
fn spectral_construction_rejects_per_edge_metric() {
    let lattice = LatticeComplex::<2, f64>::square_torus(4);
    let n1 = lattice.num_cells(1);
    let metric = CubicalReggeGeometry::<2, f64>::from_edge_lengths(vec![1.0; n1]);
    let m = manifold_with_metric(lattice, metric);
    let err = DecNsRate::new(&m, NU, None)
        .unwrap()
        .with_spectral_diffusion()
        .unwrap_err();
    assert!(format!("{err}").contains("spacings"), "{err}");
}

/// March-level gate: a multi-step solver run with spectral diffusion must
/// track the operator path at rounding, which implies identical observed
/// convergence orders on the Taylor–Green ladder.
#[test]
fn spectral_march_tracks_operator_march() {
    let n = 8usize;
    let m = manifold_with_metric(
        LatticeComplex::<2, f64>::square_torus(n),
        CubicalReggeGeometry::unit(),
    );
    let n1 = m.complex().num_cells(1);
    // Divergence-free-ish smooth seed via the solver's own projection.
    let n0 = m.complex().num_cells(0);
    let two_pi = core::f64::consts::TAU;
    let mut vertex = vec![0.0; 2 * n0];
    for j in 0..n {
        for i in 0..n {
            let (x, y) = (i as f64 / n as f64, j as f64 / n as f64);
            let v = j * n + i;
            vertex[2 * v] = (two_pi * x).sin() * (two_pi * y).cos();
            vertex[2 * v + 1] = -(two_pi * x).cos() * (two_pi * y).sin();
        }
    }
    let vertex_t = CausalTensor::new(vertex, vec![2 * n0]).unwrap();

    let operator = DecNsSolver::new(&m, NU, 0.01, None).unwrap();
    let spectral = DecNsSolver::new(&m, NU, 0.01, None)
        .unwrap()
        .with_spectral_diffusion()
        .unwrap();

    let mut s_a = operator.seed_from_vertex_vectors(&vertex_t).unwrap();
    let mut s_b = spectral.seed_from_vertex_vectors(&vertex_t).unwrap();
    for _ in 0..5 {
        s_a = operator.step(&s_a).unwrap().into_state();
        s_b = spectral.step(&s_b).unwrap().into_state();
    }
    let _ = n1;
    for (i, (x, y)) in s_a
        .as_one_form()
        .as_slice()
        .iter()
        .zip(s_b.as_one_form().as_slice().iter())
        .enumerate()
    {
        assert!(
            (x - y).abs() < 1e-9,
            "edge {i} after 5 steps: operator {x} vs spectral {y}"
        );
    }
}
