/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use core::f64::consts::PI;
use core::fmt::Debug;
use deep_causality_algebra::RealField;
use deep_causality_multivector::{CausalMultiVector, Metric};
use deep_causality_num::{BFloat16, FromPrimitive};
use deep_causality_num_complex::Complex;
use deep_causality_physics::{
    Displacement, Energy, GRAPHENE_LATTICE_CONST, Momentum, PhysicsErrorEnum,
    REDUCED_PLANCK_CONSTANT, Ratio, Speed, Stiffness, TwistAngle, bistritzer_macdonald_kernel,
    foppl_von_karman_strain_kernel, foppl_von_karman_strain_simple_kernel,
};
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{Manifold, PointCloud, SimplicialManifold};

fn check_bistritzer_macdonald<R: RealField + FromPrimitive + Debug>(rounding_units: f64) {
    // Energies in units of w, wavevectors in units of k_theta, from Bistritzer and MacDonald,
    // PNAS 108, 12233 (2011), arXiv:1009.4203, eqs. 1-3, in the conventions of the kernel:
    // H_0 = hbar v sigma . k, H_j = hbar v sigma . (k + q_j),
    // T_1 = w (1, 1; 1, 1), T_2 = w (1, z*; z, 1), T_3 = w (1, z; z*, 1), z = e^(2 pi i / 3),
    // and k_theta = 2 K sin(theta / 2) with K = 4 pi / (3 a).
    let r = |x: f64| R::from_f64(x).unwrap();
    let theta = 1.1_f64.to_radians();
    let (w, vf) = (1.76e-20, 1.0e6); // 110 meV in Joules, m/s
    let k_theta = 2.0 * 4.0 * PI / (3.0 * GRAPHENE_LATTICE_CONST) * (theta / 2.0).sin();
    let (kx, ky) = (0.3 * k_theta, -0.2 * k_theta);
    let scale = REDUCED_PLANCK_CONSTANT * vf;

    let mut k = vec![R::zero(); 8];
    (k[1], k[2]) = (r(kx), r(ky));
    let h = bistritzer_macdonald_kernel(
        TwistAngle::new(r(theta)).unwrap(),
        Energy::new(r(w)).unwrap(),
        Speed::new(r(vf)).unwrap(),
        Momentum::new(CausalMultiVector::new(k, Metric::Euclidean(3)).unwrap()),
        1,
    )
    .unwrap();
    assert_eq!(h.shape(), &[8, 8]);

    let s = 0.75_f64.sqrt();
    let shifts = [(0.0, 0.0), (0.0, -1.0), (s, 0.5), (-s, 0.5)];
    // The phase of T_j at (row 1, column 0); its conjugate sits at (0, 1).
    let phases = [(1.0, 0.0), (-0.5, s), (-0.5, -s)];
    let mut want = [[(0.0, 0.0); 8]; 8];
    for (j, (qx, qy)) in shifts.into_iter().enumerate() {
        let (x, y) = (scale * (kx + qx * k_theta), scale * (ky + qy * k_theta));
        want[2 * j][2 * j + 1] = (x, -y);
        want[2 * j + 1][2 * j] = (x, y);
    }
    for (j, (re, im)) in phases.into_iter().enumerate() {
        let b = 2 * (j + 1);
        // T_j is Hermitian, so both off-diagonal blocks hold the same matrix.
        for (row, col) in [(b, 0), (0, b)] {
            want[row][col] = (w, 0.0);
            want[row + 1][col + 1] = (w, 0.0);
            want[row + 1][col] = (w * re, w * im);
            want[row][col + 1] = (w * re, -w * im);
        }
    }
    let tolerance = r(scale * k_theta) * R::epsilon() * r(rounding_units);
    for (row, entries) in want.iter().enumerate() {
        for (col, (re, im)) in entries.iter().enumerate() {
            let got = h.as_slice()[row * 8 + col];
            assert!(
                (got.re - r(*re)).abs() <= tolerance && (got.im - r(*im)).abs() <= tolerance,
                "H[{row}][{col}] = {got:?}, expected ({re}, {im})"
            );
        }
    }
}

#[test]
fn test_bistritzer_macdonald_matches_the_published_matrix() {
    check_bistritzer_macdonald::<BFloat16>(16.0);
    check_bistritzer_macdonald::<f32>(16.0);
    check_bistritzer_macdonald::<f64>(16.0);
}

#[test]
fn test_bistritzer_macdonald_gives_the_published_dirac_velocity() {
    // Bistritzer and MacDonald, PNAS 108, 12233 (2011), arXiv:1009.4203, eq. 4: the velocity at
    // the Dirac point is v* / v = (1 - 3 a^2) / (1 + 6 a^2), a = w / (hbar v k_theta). To first
    // order in k and E, eliminating the shells from H Psi = E Psi leaves
    // (H_0 - sum_j T_j^+ H_j^-1 T_j) psi = E (1 + sum_j T_j^+ H_j^-2 T_j) psi.
    type M = [[Complex<f64>; 2]; 2];
    let mul = |a: M, b: M| -> M {
        core::array::from_fn(|r| core::array::from_fn(|c| a[r][0] * b[0][c] + a[r][1] * b[1][c]))
    };
    let vf = 1.0e6;
    let w = 1.76e-20; // 110 meV
    for degrees in [0.8, 1.1, 2.0, 5.0_f64] {
        let theta = degrees.to_radians();
        let k_theta = 8.0 * PI / (3.0 * GRAPHENE_LATTICE_CONST) * (theta / 2.0).sin();
        let k = 1e-5 * k_theta;
        let mut momentum = vec![0.0; 8];
        momentum[1] = k;
        let h = bistritzer_macdonald_kernel(
            TwistAngle::new(theta).unwrap(),
            Energy::new(w).unwrap(),
            Speed::new(vf).unwrap(),
            Momentum::new(CausalMultiVector::new(momentum, Metric::Euclidean(3)).unwrap()),
            1,
        )
        .unwrap();
        let block = |row: usize, col: usize| -> M {
            core::array::from_fn(|r| {
                core::array::from_fn(|c| h.as_slice()[(2 * row + r) * 8 + 2 * col + c])
            })
        };

        let mut coupling = block(0, 0)[0][1];
        let mut norm = 1.0;
        for j in 1..4 {
            let shell = block(j, j);
            // H_j = d . sigma, so H_j^-1 = H_j / |d|^2 and H_j^-2 = 1 / |d|^2.
            let d2 = shell[0][1].re.powi(2) + shell[0][1].im.powi(2);
            let folded = mul(block(0, j), mul(shell, block(j, 0)));
            coupling -= folded[0][1] * (1.0 / d2);
            norm += mul(block(0, j), block(j, 0))[0][0].re / d2;
        }
        let modulus = (coupling.re.powi(2) + coupling.im.powi(2)).sqrt();
        let velocity = modulus / norm / (REDUCED_PLANCK_CONSTANT * vf * k);

        let a2 = (w / (REDUCED_PLANCK_CONSTANT * vf * k_theta)).powi(2);
        let published = ((1.0 - 3.0 * a2) / (1.0 + 6.0 * a2)).abs();
        assert!(
            (velocity - published).abs() < 1e-4,
            "{degrees} degrees: v*/v = {velocity}, published {published}"
        );
    }
}

#[test]
fn test_bistritzer_macdonald_refuses_a_non_finite_wavevector() {
    // Slots 1 and 2 hold kx and ky; the model does not read the others.
    for slot in 0..8 {
        let mut k = vec![0.0; 8];
        k[slot] = f64::NAN;
        let err = bistritzer_macdonald_kernel(
            TwistAngle::from_degrees(1.1),
            Energy::new(1.76e-20).unwrap(),
            Speed::new(1e6).unwrap(),
            Momentum::new(CausalMultiVector::new(k, Metric::Euclidean(3)).unwrap()),
            1,
        )
        .unwrap_err();
        assert!(
            matches!(err.0, PhysicsErrorEnum::NumericalInstability { .. }),
            "slot {slot}"
        );
    }
}

#[test]
fn test_bistritzer_macdonald_first_shell_is_equidistant() {
    // The three first-shell vectors q_j have length k_theta and sit 120 degrees apart, which
    // holds only with the sqrt(3)/2 component in q_2 and q_3. At k = 0 each shell block is
    // H(q_j), whose off-diagonal entry has modulus hbar * v_F * |q_j|, so all three agree.
    let theta = TwistAngle::from_degrees(1.1);
    let w = Energy::new(0.11).unwrap();
    let vf = Speed::new(1e6).unwrap();
    let k = Momentum::new(CausalMultiVector::new(vec![0.0; 8], Metric::Euclidean(3)).unwrap());

    let ham = bistritzer_macdonald_kernel::<f64>(theta, w, vf, k, 1).unwrap();
    let data = ham.as_slice();
    let modulus = |blk: usize| {
        let c = data[(2 * blk) * 8 + (2 * blk + 1)];
        (c.re * c.re + c.im * c.im).sqrt()
    };

    let (m1, m2, m3) = (modulus(1), modulus(2), modulus(3));
    assert!(m1 > 0.0);
    assert!((m2 - m1).abs() <= 1e-12 * m1, "|q_2| = {m2}, |q_1| = {m1}");
    assert!((m3 - m1).abs() <= 1e-12 * m1, "|q_3| = {m3}, |q_1| = {m1}");
}

#[test]
fn test_bistritzer_macdonald_cutoff_error() {
    let theta = TwistAngle::new(0.1).unwrap();
    let w = Energy::new(0.1).unwrap();
    let vf = Speed::new(1e6).unwrap();
    let k = Momentum::default();

    let res = bistritzer_macdonald_kernel(theta, w, vf, k, 2);
    assert!(
        matches!(
            res.as_ref().unwrap_err().0,
            PhysicsErrorEnum::CalculationError { .. }
        ),
        "expected a CalculationError refusal"
    );
}

#[test]
fn test_foppl_von_karman_strain_simple() {
    // Strain eps = diag(1, 1) (2x2)
    let eps_data = vec![1.0, 0.0, 0.0, 1.0];
    let eps_tensor = CausalTensor::new(eps_data, vec![2, 2]).unwrap();
    let disp_u = Displacement::new(eps_tensor);
    // disp_w removed

    let e = Stiffness::<f64>::new(100.0).unwrap();
    let nu = Ratio::new(0.5).unwrap();

    let res = foppl_von_karman_strain_simple_kernel(&disp_u, e, nu);
    assert!(res.is_ok());

    let sigma = res.unwrap();
    // Expected: sigma = E/(1-nu) * I = 100/0.5 * I = 200 * I
    let data = sigma.data();
    assert!((data[0] - 200.0).abs() < 1e-10);
    assert!((data[3] - 200.0).abs() < 1e-10);
}

fn check_plane_stress<R: RealField + FromPrimitive + Default + Debug>(rounding_units: f64) {
    // Hooke's law for plane stress, inverted: eps_xx = (s_xx - nu s_yy) / E,
    // eps_yy = (s_yy - nu s_xx) / E, eps_xy = (1 + nu) s_xy / E. Building the strain from a
    // chosen stress and recovering that stress checks the prefactor, the coupling and the shear.
    let r = |x: f64| R::from_f64(x).unwrap();
    let (e, nu) = (200.0, 0.25);
    let (xx, yy, xy) = (3.0, -7.0, 5.0);
    let strain = CausalTensor::new(
        vec![
            r((xx - nu * yy) / e),
            r((1.0 + nu) * xy / e),
            r((1.0 + nu) * xy / e),
            r((yy - nu * xx) / e),
        ],
        vec![2, 2],
    );
    let sigma = foppl_von_karman_strain_simple_kernel(
        &Displacement::new(strain.unwrap()),
        Stiffness::new(r(e)).unwrap(),
        Ratio::new(r(nu)).unwrap(),
    )
    .unwrap();
    assert_eq!(sigma.shape(), &[2, 2]);
    for (got, want) in sigma.as_slice().iter().zip([xx, xy, xy, yy]) {
        assert!(
            (*got - r(want)).abs() <= r(7.0 * rounding_units) * R::epsilon(),
            "{got:?}, expected {want}"
        );
    }
}

#[test]
fn test_foppl_von_karman_strain_simple_inverts_hookes_law() {
    check_plane_stress::<BFloat16>(8.0);
    check_plane_stress::<f32>(8.0);
    check_plane_stress::<f64>(8.0);
}

#[test]
fn test_foppl_von_karman_refuses_a_poisson_ratio_outside_the_open_unit_interval() {
    let strain = Displacement::new(CausalTensor::new(vec![0.1; 4], vec![2, 2]).unwrap());
    let flat = create_flat_manifold();
    let e = Stiffness::<f64>::new(100.0).unwrap();
    for nu in [1.0, -1.0, 1.5, -2.0, f64::NAN] {
        let nu = Ratio::new_unchecked(nu);
        for err in [
            foppl_von_karman_strain_simple_kernel(&strain, e, nu).unwrap_err(),
            foppl_von_karman_strain_kernel(&flat, &flat, e, nu).unwrap_err(),
        ] {
            assert!(matches!(
                err.0,
                PhysicsErrorEnum::PhysicalInvariantBroken { .. }
            ));
        }
    }
}

#[test]
fn test_foppl_von_karman_refuses_a_non_finite_stress() {
    let e = Stiffness::<f64>::new(100.0).unwrap();
    let nu = Ratio::new(0.3).unwrap();
    let strain = Displacement::new(CausalTensor::new(vec![f64::MAX; 4], vec![2, 2]).unwrap());
    let steep = manifold_with_data(vec![0.0, 1e200, 0.0, 0.0, 0.0, 0.0, 0.0]);
    for err in [
        foppl_von_karman_strain_simple_kernel(&strain, e, nu).unwrap_err(),
        foppl_von_karman_strain_kernel(&create_flat_manifold(), &steep, e, nu).unwrap_err(),
    ] {
        assert!(matches!(
            err.0,
            PhysicsErrorEnum::NumericalInstability { .. }
        ));
    }
}

#[test]
fn test_foppl_von_karman_strain_simple_refuses_a_three_dimensional_strain() {
    let strain = Displacement::new(CausalTensor::new(vec![0.1; 9], vec![3, 3]).unwrap());
    let res = foppl_von_karman_strain_simple_kernel(
        &strain,
        Stiffness::<f64>::new(100.0).unwrap(),
        Ratio::new(0.3).unwrap(),
    );
    assert!(matches!(
        res.unwrap_err().0,
        PhysicsErrorEnum::DimensionMismatch { .. }
    ));
}

#[test]
fn test_foppl_von_karman_strain_full_on_each_edge() {
    // sigma = E / (1 - nu^2) (du + dw^2 / 2) with E = 96 and nu = 1/2, so the prefactor is 128.
    let u = [1.0, -2.0, 3.0];
    let w = [0.5, 2.0, -1.0];
    let slab = |v: [f64; 3]| manifold_with_data(vec![v[0], v[1], v[2], 9.0, 9.0, 9.0, 9.0]);
    let u_man = slab(u);
    let sigma = foppl_von_karman_strain_kernel(
        &u_man,
        &slab(w),
        Stiffness::new(96.0).unwrap(),
        Ratio::new(0.5).unwrap(),
    )
    .unwrap();
    let edges = u_man.complex().skeletons()[1].simplices();
    assert_eq!(sigma.shape(), &[edges.len()]);
    for (edge, got) in edges.iter().zip(sigma.as_slice()) {
        let (a, b) = (edge.vertices()[0], edge.vertices()[1]);
        let (du, dw) = (u[b] - u[a], w[b] - w[a]);
        let want = 128.0 * (du + 0.5 * dw * dw);
        assert!(
            (got - want).abs() < 1e-10,
            "edge ({a}, {b}): {got}, expected {want}"
        );
    }
}

/// The triangular manifold with caller-supplied vertex data, so the strain is not identically
/// zero. `create_flat_manifold` fills every simplex with `0.0`, where `du` and `dw` both vanish
/// and any implementation of the strain returns zero.
fn manifold_with_data(data: Vec<f64>) -> SimplicialManifold<f64, f64> {
    let points = CausalTensor::new(vec![0.0, 0.0, 1.0, 0.0, 0.5, 0.866], vec![3, 2]).unwrap();
    let point_cloud =
        PointCloud::new(points, CausalTensor::new(vec![0.0; 3], vec![3]).unwrap(), 0).unwrap();
    let complex = point_cloud.triangulate(1.1).unwrap();
    let num = complex.total_simplices();
    assert_eq!(data.len(), num, "data must match the simplex count");
    Manifold::new(complex, CausalTensor::new(data, vec![num]).unwrap(), 0).unwrap()
}

// Helper for manifold tests
fn create_flat_manifold() -> SimplicialManifold<f64, f64> {
    let points = CausalTensor::new(vec![0.0, 0.0, 1.0, 0.0, 0.5, 0.866], vec![3, 2]).unwrap();
    let point_cloud =
        PointCloud::new(points, CausalTensor::new(vec![0.0; 3], vec![3]).unwrap(), 0).unwrap();
    let complex = point_cloud.triangulate(1.1).unwrap();
    let num = complex.total_simplices();
    // Data initialized to 0.0
    Manifold::new(
        complex,
        CausalTensor::new(vec![0.0; num], vec![num]).unwrap(),
        0,
    )
    .unwrap()
}

#[test]
fn test_foppl_von_karman_strain_simple_rank_error() {
    // Strain tensor with Rank 1 (not Rank 2) trips the DimensionMismatch
    // guard in foppl_von_karman_strain_simple_kernel (moire.rs:199-201).
    let eps_tensor = CausalTensor::new(vec![1.0, 0.0, 0.0, 1.0], vec![4]).unwrap();
    let disp_u = Displacement::new(eps_tensor);

    let e = Stiffness::<f64>::new(100.0).unwrap();
    let nu = Ratio::new(0.5).unwrap();

    let res = foppl_von_karman_strain_simple_kernel(&disp_u, e, nu);
    assert!(
        matches!(
            res.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

// Build a manifold from a point cloud with a configurable number of vertices,
// so two manifolds can differ in vertex/edge count and thus produce
// exterior-derivative fields of mismatched shape.
fn create_line_manifold() -> SimplicialManifold<f64, f64> {
    // Two points => 1 edge, fewer simplices than the triangular manifold.
    let points = CausalTensor::new(vec![0.0, 0.0, 1.0, 0.0], vec![2, 2]).unwrap();
    let point_cloud =
        PointCloud::new(points, CausalTensor::new(vec![0.0; 2], vec![2]).unwrap(), 0).unwrap();
    let complex = point_cloud.triangulate(1.1).unwrap();
    let num = complex.total_simplices();
    Manifold::new(
        complex,
        CausalTensor::new(vec![0.0; num], vec![num]).unwrap(),
        0,
    )
    .unwrap()
}

#[test]
fn test_foppl_von_karman_strain_full_shape_mismatch() {
    // u_manifold (triangle, 3 vertices) and w_manifold (line, 2 vertices) produce
    // gradient fields of different shape, tripping the DimensionMismatch guard
    // in foppl_von_karman_strain_kernel (moire.rs:277-279).
    let u_man = create_flat_manifold(); // 3 vertices
    let w_man = create_line_manifold(); // 2 vertices
    let e = Stiffness::<f64>::new(100.0).unwrap();
    let nu = Ratio::new(0.3).unwrap();

    let res = foppl_von_karman_strain_kernel(&u_man, &w_man, e, nu);
    assert!(
        matches!(
            res.as_ref().unwrap_err().0,
            PhysicsErrorEnum::DimensionMismatch { .. }
        ),
        "expected a DimensionMismatch refusal"
    );
}

#[test]
fn test_foppl_von_karman_strain_full_vanishes_on_a_flat_manifold() {
    // The flat limit: with zero displacement both `du` and `dw` vanish, so the strain is zero for
    // any implementation. It pins nothing on its own and sits beside the two tests below.
    let u_man = create_flat_manifold();
    let w_man = create_flat_manifold();
    let e = Stiffness::<f64>::new(100.0).unwrap();
    let nu = Ratio::new(0.3).unwrap();

    let sigma = foppl_von_karman_strain_kernel(&u_man, &w_man, e, nu).unwrap();
    for val in sigma.data() {
        assert!((val - 0.0).abs() < 1e-10);
    }
}

#[test]
fn test_foppl_von_karman_strain_full_is_non_zero_for_a_displaced_manifold() {
    let u_man = manifold_with_data(vec![1.0, -2.0, 3.0, 0.0, 0.0, 0.0, 0.0]);
    let w_man = create_flat_manifold();
    let e = Stiffness::<f64>::new(100.0).unwrap();
    let nu = Ratio::new(0.3).unwrap();

    let sigma = foppl_von_karman_strain_kernel(&u_man, &w_man, e, nu).unwrap();
    assert!(
        sigma.data().iter().any(|v: &f64| v.abs() > 1e-9),
        "an in-plane displacement must produce a non-zero stress"
    );
}

#[test]
fn test_foppl_von_karman_out_of_plane_term_is_quadratic_in_the_deflection() {
    // eps = du + (1/2)(dw)^2, so the out-of-plane contribution is quadratic in w while the
    // in-plane one is linear in u. Holding u fixed and doubling w must quadruple the difference
    // from the w = 0 case:
    //
    //     sigma(u, 2w) - sigma(u, 0) = 4 [sigma(u, w) - sigma(u, 0)]
    //
    // A strain that dropped the square, or took `dw` linearly, only doubles it.
    let e = Stiffness::<f64>::new(100.0).unwrap();
    let nu = Ratio::new(0.3).unwrap();
    let u_man = manifold_with_data(vec![0.5, -1.0, 1.5, 0.0, 0.0, 0.0, 0.0]);
    let w = vec![1.0, -2.0, 3.0, 0.0, 0.0, 0.0, 0.0];
    let w2: Vec<f64> = w.iter().map(|v| v * 2.0).collect();

    let flat = foppl_von_karman_strain_kernel(&u_man, &create_flat_manifold(), e, nu).unwrap();
    let single = foppl_von_karman_strain_kernel(&u_man, &manifold_with_data(w), e, nu).unwrap();
    let doubled = foppl_von_karman_strain_kernel(&u_man, &manifold_with_data(w2), e, nu).unwrap();

    let base: &[f64] = flat.data();
    let one: &[f64] = single.data();
    let two: &[f64] = doubled.data();

    let mut saw_a_contribution = false;
    for i in 0..base.len() {
        let from_w = one[i] - base[i];
        let from_2w = two[i] - base[i];
        if from_w.abs() > 1e-9 {
            saw_a_contribution = true;
        }
        assert!(
            (from_2w - 4.0 * from_w).abs() < 1e-9,
            "component {i}: doubling w gave {from_2w}, expected 4 x {from_w}"
        );
    }
    assert!(
        saw_a_contribution,
        "the out-of-plane term must actually contribute, or the relation above is vacuous"
    );
}
