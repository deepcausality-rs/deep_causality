/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_metric::Metric;
use deep_causality_tensor::{CausalTensor, Tensor};
use deep_causality_topology::{
    GaugeField, GaugeFieldOps, Manifold, SO3_1, SU2, SU3, Simplex, SimplicialComplexBuilder,
    SimplicialManifold, TopologyError, TopologyErrorEnum, U1,
};

fn create_test_manifold() -> SimplicialManifold<f64, f64> {
    let mut builder = SimplicialComplexBuilder::new(0);
    builder
        .add_simplex(Simplex::new(vec![0]))
        .expect("Failed to add simplex");
    let complex = builder.build::<f64>().expect("Failed to build complex");

    // Create dummy data
    let data = CausalTensor::zeros(&[1]);

    Manifold::new(complex, data, 0).expect("Failed to create manifold")
}

/// Three points: the two vertices and the edge of a single 1-simplex.
fn three_point_manifold() -> SimplicialManifold<f64, f64> {
    let mut builder = SimplicialComplexBuilder::new(1);
    builder
        .add_simplex(Simplex::new(vec![0, 1]))
        .expect("Failed to add simplex");
    let complex = builder.build::<f64>().expect("Failed to build complex");
    let data = CausalTensor::zeros(&[complex.total_simplices()]);
    Manifold::new(complex, data, 0).expect("Failed to create manifold")
}

/// A potential on three points that varies from point to point and from component to component.
const A_U1: [f64; 12] = [
    1.0, 2.0, 4.0, 8.0, //
    2.0, 7.0, 4.0, 10.0, //
    5.0, 5.0, 9.0, 1.0,
];

fn u1_field(connection: CausalTensor<f64>) -> GaugeField<U1, f64, f64> {
    GaugeField::with_default_metric(
        three_point_manifold(),
        connection,
        CausalTensor::zeros(&[3, 4, 4, 1]),
    )
    .expect("Failed to create the U(1) field")
}

/// An su(2)-valued potential `A_μ^a(p)` on three points without a symmetry between its entries.
fn su2_connection() -> Vec<f64> {
    (0..36)
        .map(|i| f64::from((i * i * 7 + i * 3) % 23 - 11) * 0.25)
        .collect()
}

fn su2_field(connection: Vec<f64>) -> GaugeField<SU2, f64, f64> {
    GaugeField::with_default_metric(
        three_point_manifold(),
        CausalTensor::from_vec(connection, &[3, 4, 3]),
        CausalTensor::zeros(&[3, 4, 4, 3]),
    )
    .expect("Failed to create the SU(2) field")
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The su(2) vector `F_μν(p)` of a `[3, 4, 4, 3]` tensor.
fn f_at(f: &CausalTensor<f64>, p: usize, mu: usize, nu: usize) -> [f64; 3] {
    [0, 1, 2].map(|a| *f.get(&[p, mu, nu, a]).expect("an index in range"))
}

/// The su(2) vector `A_μ(p)`.
fn a_at(a: &[f64], p: usize, mu: usize) -> [f64; 3] {
    [0, 1, 2].map(|i| a[(p * 4 + mu) * 3 + i])
}

/// Entries are at most about 50 and every operation is a sum of a few products.
const TOL: f64 = 1e-12;

fn assert_close(got: [f64; 3], want: [f64; 3], what: &str) {
    for (g, w) in got.iter().zip(&want) {
        assert!((g - w).abs() < TOL, "{what}: {got:?} against {want:?}");
    }
}

#[test]
fn test_gauge_transform_maps_every_component_of_both_tensors() {
    let connection = CausalTensor::from_vec(vec![1.0, 2.0, 3.0, 4.0], &[1, 4, 1]);
    let field_strength = CausalTensor::from_vec((0..16).map(f64::from).collect(), &[1, 4, 4, 1]);
    let field: GaugeField<U1, f64, f64> = GaugeField::new(
        create_test_manifold(),
        Metric::Euclidean(4),
        connection,
        field_strength,
    )
    .expect("Failed to create field");

    let transformed =
        GaugeFieldOps::<f64>::gauge_transform(&field, |x| 2.0 * x + 1.0).expect("Transform failed");

    assert_eq!(
        transformed.connection(),
        &CausalTensor::from_vec(vec![3.0, 5.0, 7.0, 9.0], &[1, 4, 1])
    );
    let odd: Vec<f64> = (0..16).map(|i| f64::from(2 * i + 1)).collect();
    assert_eq!(
        transformed.field_strength(),
        &CausalTensor::from_vec(odd, &[1, 4, 4, 1])
    );
    assert_eq!(transformed.metric(), Metric::Euclidean(4));
}

#[test]
fn test_merge_fields_couples_current_with_potential() {
    // The coupling is not symmetric, so exchanging the two fields shows.
    let field = |metric, conn: [f64; 4], fs_scale: f64| {
        let fs = (0..16).map(|i| f64::from(i) * fs_scale).collect();
        GaugeField::<U1, f64, f64>::new(
            create_test_manifold(),
            metric,
            CausalTensor::from_vec(conn.to_vec(), &[1, 4, 1]),
            CausalTensor::from_vec(fs, &[1, 4, 4, 1]),
        )
        .expect("Failed to create field")
    };
    let current = field(Metric::Euclidean(4), [1.0, 2.0, 3.0, 4.0], 1.0);
    let potential = field(Metric::Minkowski(4), [5.0, 7.0, 11.0, 13.0], 10.0);

    let merged = GaugeFieldOps::<f64>::merge_fields(&current, &potential, |a, b| a - 2.0 * b)
        .expect("Merge failed");

    assert_eq!(
        merged.connection(),
        &CausalTensor::from_vec(vec![-9.0, -12.0, -19.0, -22.0], &[1, 4, 1])
    );
    let fs: Vec<f64> = (0..16).map(|i| f64::from(-19 * i)).collect();
    assert_eq!(
        merged.field_strength(),
        &CausalTensor::from_vec(fs, &[1, 4, 4, 1])
    );
    assert_eq!(merged.metric(), Metric::Minkowski(4));
}

#[test]
fn test_merge_fields_on_different_bases_is_an_error() {
    let one_point: GaugeField<U1, f64, f64> = GaugeField::with_default_metric(
        create_test_manifold(),
        CausalTensor::zeros(&[1, 4, 1]),
        CausalTensor::zeros(&[1, 4, 4, 1]),
    )
    .expect("Failed to create field");
    let three_points = u1_field(CausalTensor::zeros(&[3, 4, 1]));

    for (current, potential) in [(&one_point, &three_points), (&three_points, &one_point)] {
        let merged = GaugeFieldOps::<f64>::merge_fields(current, potential, |a, b| a + b);
        assert!(matches!(
            merged,
            Err(TopologyError(TopologyErrorEnum::GaugeFieldError(msg)))
                if msg.contains("different sizes")
        ));
    }
}

#[test]
fn test_abelian_field_strength_values() {
    // `F_μν(p) = D_ν(p) - D_μ(p)`. `D(p) = A(p+1) - A(p)` is (1, 5, 0, 2) and (3, -2, 5, -9); the
    // last point has no successor and uses `D = A = (5, 5, 9, 1)`.
    let field = u1_field(CausalTensor::from_vec(A_U1.to_vec(), &[3, 4, 1]));
    let f = GaugeFieldOps::compute_field_strength_abelian(&field).expect("U(1) is abelian");

    #[rustfmt::skip]
    let expected = vec![
         0.0,  4.0, -1.0,   1.0,
        -4.0,  0.0, -5.0,  -3.0,
         1.0,  5.0,  0.0,   2.0,
        -1.0,  3.0, -2.0,   0.0,

         0.0, -5.0,  2.0, -12.0,
         5.0,  0.0,  7.0,  -7.0,
        -2.0, -7.0,  0.0, -14.0,
        12.0,  7.0, 14.0,   0.0,

         0.0,  0.0,  4.0,  -4.0,
         0.0,  0.0,  4.0,  -4.0,
        -4.0, -4.0,  0.0,  -8.0,
         4.0,  4.0,  8.0,   0.0,
    ];
    assert_eq!(f, CausalTensor::from_vec(expected, &[3, 4, 4, 1]));
}

#[test]
fn test_field_strength_does_not_depend_on_how_the_connection_states_its_shape() {
    // `GaugeField::new` accepts any shape with the right number of elements.
    let reference = GaugeFieldOps::compute_field_strength_abelian(&u1_field(
        CausalTensor::from_vec(A_U1.to_vec(), &[3, 4, 1]),
    ));
    let flat = GaugeFieldOps::compute_field_strength_abelian(&u1_field(CausalTensor::from_vec(
        A_U1.to_vec(),
        &[12],
    )));
    assert!(reference.is_some());
    assert_eq!(flat, reference);
}

/// A tensor returned by `permute_axes` keeps the storage order of its source, so an operation
/// that walks the storage pairs the values with the wrong indices.
#[test]
fn test_operations_follow_the_shape_of_a_permuted_connection() {
    let plain = su2_connection();
    // The same potential stored with the Lie-algebra index before the spacetime index.
    let mut stored = vec![0.0; 36];
    for p in 0..3 {
        for mu in 0..4 {
            for a in 0..3 {
                stored[(p * 3 + a) * 4 + mu] = plain[(p * 4 + mu) * 3 + a];
            }
        }
    }
    let permuted = CausalTensor::from_vec(stored, &[3, 3, 4])
        .permute_axes(&[0, 2, 1])
        .expect("a permutation of three axes");
    let fs = CausalTensor::zeros(&[3, 4, 4, 3]);
    let view: GaugeField<SU2, f64, f64> =
        GaugeField::with_default_metric(three_point_manifold(), permuted.clone(), fs.clone())
            .expect("Failed to create field");
    let reference = su2_field(plain);

    assert_eq!(
        GaugeFieldOps::compute_field_strength_non_abelian(&view, 0.5),
        GaugeFieldOps::compute_field_strength_non_abelian(&reference, 0.5)
    );
    assert_eq!(
        GaugeFieldOps::<f64>::gauge_transform(&view, |x| 2.0 * x)
            .expect("Transform failed")
            .connection(),
        GaugeFieldOps::<f64>::gauge_transform(&reference, |x| 2.0 * x)
            .expect("Transform failed")
            .connection()
    );
    assert_eq!(
        GaugeFieldOps::<f64>::merge_fields(&view, &reference, |a, b| a - b)
            .expect("Merge failed")
            .connection(),
        &CausalTensor::zeros(&[3, 4, 3])
    );
    assert_eq!(
        GaugeFieldOps::gauge_rotation(&permuted, &fs, 0, 2, 0.8, 0.6),
        GaugeFieldOps::gauge_rotation(reference.connection(), &fs, 0, 2, 0.8, 0.6)
    );
}

/// Without coupling the three su(2) components are independent abelian fields.
#[test]
fn test_uncoupled_non_abelian_field_strength_is_three_abelian_ones() {
    let a = su2_connection();
    let f = GaugeFieldOps::compute_field_strength_non_abelian(&su2_field(a.clone()), 0.0);
    assert_eq!(f.shape(), &[3, 4, 4, 3]);

    for component in 0..3 {
        let a_component: Vec<f64> = a.iter().copied().skip(component).step_by(3).collect();
        let abelian = GaugeFieldOps::compute_field_strength_abelian(&u1_field(
            CausalTensor::from_vec(a_component, &[3, 4, 1]),
        ))
        .expect("U(1) is abelian");
        let f_component: Vec<f64> = f
            .as_slice()
            .iter()
            .copied()
            .skip(component)
            .step_by(3)
            .collect();
        assert_eq!(f_component, abelian.as_slice(), "component {component}");
    }
}

/// The structure constants of su(2) are those of the cross product, so the self-interaction term
/// is `g A_μ × A_ν`.
#[test]
fn test_su2_self_interaction_is_the_cross_product() {
    let g = 0.5;
    let a = su2_connection();
    let field = su2_field(a.clone());
    let coupled = GaugeFieldOps::compute_field_strength_non_abelian(&field, g);
    let uncoupled = GaugeFieldOps::compute_field_strength_non_abelian(&field, 0.0);

    for p in 0..3 {
        for mu in 0..4 {
            for nu in 0..4 {
                let (f, f0) = (f_at(&coupled, p, mu, nu), f_at(&uncoupled, p, mu, nu));
                let commutator = cross(a_at(&a, p, mu), a_at(&a, p, nu));
                assert_close(
                    [0, 1, 2].map(|i| f[i] - f0[i]),
                    commutator.map(|c| g * c),
                    &format!("point {p}, F_{mu}{nu}"),
                );
                assert_close(
                    f_at(&coupled, p, nu, mu),
                    f.map(|x| -x),
                    &format!("antisymmetry at point {p}, F_{mu}{nu}"),
                );
            }
        }
    }
}

/// In the Gell-Mann basis f^{147} = 1/2 and f^{123} = 1 (Gell-Mann, Phys. Rev. 125 (1962) 1067,
/// Table II). With `A_0 = 2 λ₁` and `A_1 = 3 λ₄ + 5 λ₂` the self-interaction is
/// `g (2·3/2) λ₇ + g (2·5) λ₃`.
#[test]
fn test_su3_self_interaction_carries_the_structure_constants() {
    let g = 0.5;
    let mut connection = vec![0.0; 4 * 8];
    connection[0] = 2.0; // A_0^1
    connection[8 + 3] = 3.0; // A_1^4
    connection[8 + 1] = 5.0; // A_1^2
    let field: GaugeField<SU3, f64, f64> = GaugeField::with_default_metric(
        create_test_manifold(),
        CausalTensor::from_vec(connection, &[1, 4, 8]),
        CausalTensor::zeros(&[1, 4, 4, 8]),
    )
    .expect("Failed to create the SU(3) field");

    let coupled = GaugeFieldOps::compute_field_strength_non_abelian(&field, g);
    let uncoupled = GaugeFieldOps::compute_field_strength_non_abelian(&field, 0.0);
    let f_01: Vec<f64> = (0..8)
        .map(|a| coupled.as_slice()[8 + a] - uncoupled.as_slice()[8 + a])
        .collect();
    assert_eq!(f_01, [0.0, 0.0, 5.0, 0.0, 0.0, 0.0, 1.5, 0.0]);
}

/// The Lorentz algebra splits into rotations `J` and boosts `K` with `[J, J] = J`, `[J, K] = K` and
/// `[K, K] = -J`. For potentials `(j, k)` and `(j', k')` the self-interaction is therefore
/// `(j × j' - k × k', j × k' + k × j')`. The Killing form of this algebra is indefinite, so its
/// structure constants are not totally antisymmetric.
#[test]
fn test_so3_1_self_interaction_is_the_lorentz_bracket() {
    let a_mu = [[-2.0, 1.0, 3.0], [3.0, 3.0, -3.0]];
    let a_nu = [[-1.0, -3.0, 0.0], [3.0, 0.0, 0.0]];
    let mut connection = vec![0.0; 4 * 6];
    connection[..3].copy_from_slice(&a_mu[0]);
    connection[3..6].copy_from_slice(&a_mu[1]);
    connection[6..9].copy_from_slice(&a_nu[0]);
    connection[9..12].copy_from_slice(&a_nu[1]);
    let field: GaugeField<SO3_1, f64, f64> = GaugeField::with_default_metric(
        create_test_manifold(),
        CausalTensor::from_vec(connection, &[1, 4, 6]),
        CausalTensor::zeros(&[1, 4, 4, 6]),
    )
    .expect("Failed to create the SO(3,1) field");

    let coupled = GaugeFieldOps::compute_field_strength_non_abelian(&field, 1.0);
    let uncoupled = GaugeFieldOps::compute_field_strength_non_abelian(&field, 0.0);
    let term = |mu: usize, nu: usize| -> Vec<f64> {
        let at = (mu * 4 + nu) * 6;
        (at..at + 6)
            .map(|i| coupled.as_slice()[i] - uncoupled.as_slice()[i])
            .collect()
    };

    let (jj, kk) = (cross(a_mu[0], a_nu[0]), cross(a_mu[1], a_nu[1]));
    let (jk, kj) = (cross(a_mu[0], a_nu[1]), cross(a_mu[1], a_nu[0]));
    let want: Vec<f64> = (0..3)
        .map(|i| jj[i] - kk[i])
        .chain((0..3).map(|i| jk[i] + kj[i]))
        .collect();
    assert_eq!(want, [9.0, 6.0, 16.0, -9.0, 12.0, -9.0]);
    assert_eq!(term(0, 1), want);
    assert_eq!(term(1, 0), want.iter().map(|x| -x).collect::<Vec<_>>());
}

/// A global gauge transformation rotates the potential in the adjoint representation, and the
/// field strength rotates with it: `F(R A) = R F(A)`.
#[test]
fn test_non_abelian_field_strength_is_covariant_under_a_global_rotation() {
    // The product of a rotation about the z-axis and one about the x-axis.
    let r = [[0.6, -0.48, 0.64], [0.8, 0.36, -0.48], [0.0, 0.8, 0.6]];
    let rotate = |v: [f64; 3]| [0, 1, 2].map(|i| (0..3).map(|j| r[i][j] * v[j]).sum::<f64>());

    let a = su2_connection();
    let rotated_a: Vec<f64> = (0..12)
        .flat_map(|i| rotate(a_at(&a, i / 4, i % 4)))
        .collect();

    let f = GaugeFieldOps::compute_field_strength_non_abelian(&su2_field(a), 0.75);
    let rotated_f = GaugeFieldOps::compute_field_strength_non_abelian(&su2_field(rotated_a), 0.75);

    for p in 0..3 {
        for mu in 0..4 {
            for nu in 0..4 {
                assert_close(
                    f_at(&rotated_f, p, mu, nu),
                    rotate(f_at(&f, p, mu, nu)),
                    &format!("point {p}, F_{mu}{nu}"),
                );
            }
        }
    }
}

/// The algebraic Bianchi identity of the self-interaction term `C_μν = F_μν(g) - F_μν(0)`:
/// `[A_λ, C_μν] + [A_μ, C_νλ] + [A_ν, C_λμ] = 0`.
#[test]
fn test_self_interaction_satisfies_the_bianchi_identity() {
    let a = su2_connection();
    let field = su2_field(a.clone());
    let coupled = GaugeFieldOps::compute_field_strength_non_abelian(&field, 1.0);
    let uncoupled = GaugeFieldOps::compute_field_strength_non_abelian(&field, 0.0);
    let c = |p, mu, nu| {
        let (f, f0) = (f_at(&coupled, p, mu, nu), f_at(&uncoupled, p, mu, nu));
        [0, 1, 2].map(|i| f[i] - f0[i])
    };

    let mut largest = 0.0f64;
    for p in 0..3 {
        for (l, m, n) in [(0, 1, 2), (0, 1, 3), (0, 2, 3), (1, 2, 3)] {
            let terms = [
                cross(a_at(&a, p, l), c(p, m, n)),
                cross(a_at(&a, p, m), c(p, n, l)),
                cross(a_at(&a, p, n), c(p, l, m)),
            ];
            largest = terms.iter().flatten().fold(largest, |x, t| x.max(t.abs()));
            let sum = [0, 1, 2].map(|i| terms.iter().map(|t| t[i]).sum::<f64>());
            assert_close(sum, [0.0; 3], &format!("point {p}, ({l}, {m}, {n})"));
        }
    }
    assert!(largest > 1.0, "the individual terms must not vanish");
}

#[test]
fn test_field_strength_from_eb_vectors() {
    let e = [1.0f64, 2.0, 3.0]; // Electric field
    let b = [0.1f64, 0.2, 0.3]; // Magnetic field

    let fs = GaugeFieldOps::field_strength_from_eb_vectors(&e, &b, 1);

    // Shape [1, 4, 4, 1] for U(1) in 4D
    assert_eq!(fs.shape(), &[1, 4, 4, 1]);

    let data = fs.as_slice();
    // F_01 = E_x = 1.0
    assert_eq!(data[1], 1.0);
    // F_10 = -E_x = -1.0
    assert_eq!(data[4], -1.0);
    // F_02 = E_y = 2.0
    assert_eq!(data[2], 2.0);
    // F_03 = E_z = 3.0
    assert_eq!(data[3], 3.0);
    // F_23 (index 11) = -B_x = -0.1
    assert_eq!(data[11], -0.1);
}

#[test]
fn test_field_strength_from_eb_is_antisymmetric_with_the_documented_signs() {
    let (e, b) = ([1.0f64, 2.0, 3.0], [5.0f64, 7.0, 11.0]);
    let f = GaugeFieldOps::field_strength_from_eb_vectors(&e, &b, 1);
    let at = |mu: usize, nu: usize| f.as_slice()[mu * 4 + nu];

    for mu in 0..4 {
        for nu in 0..4 {
            assert_eq!(at(mu, nu), -at(nu, mu), "F_{mu}{nu}");
        }
    }
    assert_eq!([at(0, 1), at(0, 2), at(0, 3)], e);

    // F_ij = -ε_ijk B_k, which is ∂_i A_j - ∂_j A_i for the lowered potential A_i = -A^i.
    assert_eq!([at(2, 3), at(3, 1), at(1, 2)], b.map(|x| -x));

    // F_μν F^μν = 2 (B² - E²) = 2 (195 - 14).
    let sign = |mu: usize| if mu == 0 { 1.0 } else { -1.0 };
    let invariant: f64 = (0..16)
        .map(|i| (i / 4, i % 4))
        .map(|(mu, nu)| sign(mu) * sign(nu) * at(mu, nu) * at(mu, nu))
        .sum();
    assert_eq!(invariant, 362.0);
}

#[test]
fn test_field_strength_from_eb_repeats_the_tensor_at_every_point() {
    let (e, b) = ([1.0f64, 2.0, 3.0], [5.0f64, 7.0, 11.0]);
    let one = GaugeFieldOps::field_strength_from_eb_vectors(&e, &b, 1);
    let three = GaugeFieldOps::field_strength_from_eb_vectors(&e, &b, 3);

    assert_eq!(three.shape(), &[3, 4, 4, 1]);
    for block in three.as_slice().chunks(16) {
        assert_eq!(block, one.as_slice());
    }

    // Zero points are read as one.
    assert_eq!(
        GaugeFieldOps::field_strength_from_eb_vectors(&e, &b, 0),
        one
    );
}

#[test]
#[should_panic(expected = "Electric field must have 3 components")]
fn test_field_strength_from_eb_invalid_e() {
    let e = [1.0f64, 2.0]; // Wrong size
    let b = [0.1f64, 0.2, 0.3];
    GaugeFieldOps::field_strength_from_eb_vectors(&e, &b, 1);
}

#[test]
#[should_panic(expected = "Magnetic field must have 3 components")]
fn test_field_strength_from_eb_invalid_b() {
    let e = [1.0f64, 2.0, 3.0];
    let b = [0.1f64, 0.2]; // Wrong size
    GaugeFieldOps::field_strength_from_eb_vectors(&e, &b, 1);
}

/// Mixing two components of tensors in which every entry is different, on two points.
#[test]
fn test_gauge_rotation_mixes_the_two_selected_components() {
    let connection = CausalTensor::from_vec((0..24).map(f64::from).collect(), &[2, 3, 4]);
    let field_strength =
        CausalTensor::from_vec((0..72).map(|i| f64::from(i * i)).collect(), &[2, 3, 3, 4]);
    let slice = |tensor: &CausalTensor<f64>, component: usize| -> Vec<f64> {
        tensor
            .as_slice()
            .iter()
            .copied()
            .skip(component)
            .step_by(4)
            .collect()
    };
    let rotate =
        |cos, sin| GaugeFieldOps::gauge_rotation(&connection, &field_strength, 1, 3, cos, sin);

    // The angle zero selects `index_b`, the right angle `index_a`.
    let (conn_b, fs_b) = rotate(1.0, 0.0);
    assert_eq!(
        conn_b,
        CausalTensor::from_vec(slice(&connection, 3), &[2, 3, 1])
    );
    assert_eq!(
        fs_b,
        CausalTensor::from_vec(slice(&field_strength, 3), &[2, 3, 3, 1])
    );
    let (conn_a, fs_a) = rotate(0.0, 1.0);
    assert_eq!(
        conn_a,
        CausalTensor::from_vec(slice(&connection, 1), &[2, 3, 1])
    );
    assert_eq!(
        fs_a,
        CausalTensor::from_vec(slice(&field_strength, 1), &[2, 3, 3, 1])
    );

    // The photon and the Z boson are the two rows of one rotation, which preserves the length
    // of the pair (W³, B) at every index.
    let (cos, sin) = (0.8, 0.6);
    let (photon, photon_fs) = rotate(cos, sin);
    let (z, z_fs) = rotate(-sin, cos);
    for (rotated, original) in [
        ([&photon, &z], [&conn_a, &conn_b]),
        ([&photon_fs, &z_fs], [&fs_a, &fs_b]),
    ] {
        for i in 0..rotated[0].len() {
            let squares = |pair: [&CausalTensor<f64>; 2]| -> f64 {
                pair.iter().map(|t| t.as_slice()[i].powi(2)).sum()
            };
            let (got, want) = (squares(rotated), squares(original));
            assert!((got - want).abs() <= 1e-14 * want, "{got} against {want}");
        }
    }
    // A_μ = W³_μ sin θ + B_μ cos θ for W³ = 1 and B = 3.
    assert!((photon.as_slice()[0] - 3.0).abs() < 1e-15);
}

fn assert_rotation_is_rejected(conn_shape: &[usize], fs_shape: &[usize], a: usize, b: usize) {
    let conn = CausalTensor::<f64>::zeros(conn_shape);
    let fs = CausalTensor::zeros(fs_shape);

    let (rotated_conn, rotated_fs) = GaugeFieldOps::gauge_rotation(&conn, &fs, a, b, 1.0, 0.0);

    let at = format!("{conn_shape:?}, {fs_shape:?}, {a}, {b}");
    assert_eq!(rotated_conn.shape(), &[0], "{at}");
    assert_eq!(rotated_fs.shape(), &[0], "{at}");
}

#[test]
fn test_gauge_rotation_invalid_shapes() {
    // Too few axes in either tensor, or in both.
    assert_rotation_is_rejected(&[2], &[1], 0, 1);
    assert_rotation_is_rejected(&[8, 2], &[2, 4, 4, 2], 0, 1);
    assert_rotation_is_rejected(&[2, 4, 2], &[32, 2], 0, 1);
    // A disagreement in one extent.
    assert_rotation_is_rejected(&[2, 4, 2], &[1, 4, 4, 2], 0, 1);
    assert_rotation_is_rejected(&[2, 4, 2], &[2, 3, 4, 2], 0, 1);
    assert_rotation_is_rejected(&[2, 4, 2], &[2, 4, 3, 2], 0, 1);
    assert_rotation_is_rejected(&[2, 4, 2], &[2, 4, 4, 3], 0, 1);
}

#[test]
fn test_compute_field_strength_abelian_non_abelian_returns_none() {
    let manifold = create_test_manifold();
    let lie_dim = 3;
    let dim = 4;
    let conn = CausalTensor::from_vec(vec![1.0; dim * lie_dim], &[1, dim, lie_dim]);
    let fs = CausalTensor::zeros(&[1, dim, dim, lie_dim]);
    let field: GaugeField<SU2, f64, f64> =
        GaugeField::with_default_metric(manifold, conn, fs).expect("create field");

    // SU2 is non-abelian => returns None
    let result = GaugeFieldOps::compute_field_strength_abelian(&field);
    assert!(result.is_none());
}

#[test]
fn test_gauge_rotation_invalid_indices() {
    // The first index past the end, in either position.
    assert_rotation_is_rejected(&[1, 4, 2], &[1, 4, 4, 2], 2, 0);
    assert_rotation_is_rejected(&[1, 4, 2], &[1, 4, 4, 2], 0, 2);
}

// ============================================================================
// Zero-dimensional connection tensors
//
// `GaugeField::new` counts elements, so a group with one spacetime dimension and one generator
// accepts a scalar tensor on a single point.
// ============================================================================

#[derive(Clone, Debug)]
struct ScalarAbelianGroup;

impl deep_causality_topology::GaugeGroup for ScalarAbelianGroup {
    const LIE_ALGEBRA_DIM: usize = 1;
    const IS_ABELIAN: bool = true;
    const SPACETIME_DIM: usize = 1;

    fn name() -> &'static str {
        "ScalarAbelian"
    }

    fn matrix_dim() -> usize {
        1
    }
}

#[test]
fn test_field_strength_abelian_scalar_connection_uses_single_point_default() {
    let manifold = create_test_manifold();

    // 0-d scalar connection: 1 element, empty shape.
    let connection = CausalTensor::new(vec![1.5_f64], Vec::new()).expect("scalar connection");
    assert!(connection.shape().is_empty());
    // Field strength expects 1*1*1*1 == 1 element; a scalar tensor also fits.
    let field_strength = CausalTensor::new(vec![0.0_f64], Vec::new()).expect("scalar fs");

    let field: GaugeField<ScalarAbelianGroup, f64, f64> =
        GaugeField::with_default_metric(manifold, connection, field_strength)
            .expect("scalar abelian field");

    let fs =
        GaugeFieldOps::compute_field_strength_abelian(&field).expect("abelian group returns Some");
    // F_00 vanishes by antisymmetry.
    assert_eq!(fs, CausalTensor::from_vec(vec![0.0], &[1, 1, 1, 1]));
}

#[test]
fn test_field_strength_non_abelian_scalar_connection_uses_single_point_default() {
    let manifold = create_test_manifold();

    let connection = CausalTensor::new(vec![2.0_f64], Vec::new()).expect("scalar connection");
    assert!(connection.shape().is_empty());
    let field_strength = CausalTensor::new(vec![0.0_f64], Vec::new()).expect("scalar fs");

    let field: GaugeField<ScalarAbelianGroup, f64, f64> =
        GaugeField::with_default_metric(manifold, connection, field_strength)
            .expect("scalar field");

    let result = GaugeFieldOps::compute_field_strength_non_abelian(&field, 0.25);
    assert_eq!(result, CausalTensor::from_vec(vec![0.0], &[1, 1, 1, 1]));
}

// ============================================================================
// An abelian group with more than one generator
// ============================================================================

/// U(1) x U(1) in three dimensions.
#[derive(Clone, Debug)]
struct TwoPhotons;

impl deep_causality_topology::GaugeGroup for TwoPhotons {
    const LIE_ALGEBRA_DIM: usize = 2;
    const IS_ABELIAN: bool = true;
    const SPACETIME_DIM: usize = 3;

    fn name() -> &'static str {
        "U(1)xU(1)"
    }

    fn matrix_dim() -> usize {
        2
    }
}

/// `F_μν^a(p) = D_ν^a(p) - D_μ^a(p)`, where `D(p) = A(p+1) - A(p)` and `D = A` at the last point.
/// Both kernels agree on it, since every structure constant of an abelian group is zero.
#[test]
fn test_abelian_field_strength_keeps_the_generators_apart() {
    // A_μ^a(p) as [p][mu][a].
    let a = [
        [[1.0, 20.0], [4.0, 50.0], [6.0, 90.0]],
        [[2.0, 70.0], [9.0, 30.0], [3.0, 10.0]],
        [[8.0, 40.0], [5.0, 80.0], [7.0, 60.0]],
    ];
    // D_μ^a(p), by hand.
    let d = [
        [[1.0, 50.0], [5.0, -20.0], [-3.0, -80.0]],
        [[6.0, -30.0], [-4.0, 50.0], [4.0, 50.0]],
        [[8.0, 40.0], [5.0, 80.0], [7.0, 60.0]],
    ];

    let connection: Vec<f64> = a.into_iter().flatten().flatten().collect();
    let field: GaugeField<TwoPhotons, f64, f64> = GaugeField::with_default_metric(
        three_point_manifold(),
        CausalTensor::from_vec(connection, &[3, 3, 2]),
        CausalTensor::zeros(&[3, 3, 3, 2]),
    )
    .expect("Failed to create field");

    let f = GaugeFieldOps::compute_field_strength_abelian(&field).expect("an abelian group");
    assert_eq!(f.shape(), &[3, 3, 3, 2]);
    for (p, d_p) in d.iter().enumerate() {
        for mu in 0..3 {
            for nu in 0..3 {
                for generator in 0..2 {
                    assert_eq!(
                        f.get(&[p, mu, nu, generator]),
                        Some(&(d_p[nu][generator] - d_p[mu][generator])),
                        "F_{mu}{nu}^{generator} at point {p}"
                    );
                }
            }
        }
    }
    assert_eq!(
        GaugeFieldOps::compute_field_strength_non_abelian(&field, 0.5),
        f
    );
}
