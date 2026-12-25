/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_tensor::CausalTensor;
use deep_causality_topology::Topology;
use deep_causality_topology::utils_tests::create_triangle_complex;
use std::sync::Arc;

#[test]
fn test_topology_cup_product() {
    let complex = Arc::new(create_triangle_complex());

    // 0-form: scalar field on vertices
    let data0 = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();
    let topo0 = Topology::new(complex.clone(), 0, data0, 0).unwrap();

    // 1-form: vector field on edges
    let data1 = CausalTensor::new(vec![0.5, 1.5, 2.5], vec![3]).unwrap();
    let topo1 = Topology::new(complex.clone(), 1, data1, 0).unwrap();

    // cup product of 0-form and 1-form should result in a 1-form
    let cup_product_result = topo0.cup_product(&topo1).unwrap();

    assert_eq!(cup_product_result.grade(), 1);
    assert_eq!(
        cup_product_result.complex().skeletons()[1]
            .simplices()
            .len(),
        3
    ); // 3 edges

    // Expected values: (v0 * e01, v0 * e02, v1 * e12)
    // Front face (0..0) for 0-form: simplex (0), (0), (1)
    // Back face (0..1) for 1-form: simplex (0,1), (0,2), (1,2)

    // Simplex 0 (0,1): front (0), back (0,1)
    // topo0 data index of Simplex(0) is 0, value 1.0
    // topo1 data index of Simplex(0,1) is 0, value 0.5
    // Result for Simplex(0,1) should be 1.0 * 0.5 = 0.5

    // Simplex 1 (0,2): front (0), back (0,2)
    // topo0 data index of Simplex(0) is 0, value 1.0
    // topo1 data index of Simplex(0,2) is 1, value 1.5
    // Result for Simplex(0,2) should be 1.0 * 1.5 = 1.5

    // Simplex 2 (1,2): front (1), back (1,2)
    // topo0 data index of Simplex(1) is 1, value 2.0
    // topo1 data index of Simplex(1,2) is 2, value 2.5
    // Result for Simplex(1,2) should be 2.0 * 2.5 = 5.0

    let expected_data = CausalTensor::new(vec![0.5, 1.5, 5.0], vec![3]).unwrap();
    assert_eq!(cup_product_result.data(), &expected_data);
}

#[test]
fn test_topology_cup_product_missing_data_self() {
    let complex = Arc::new(create_triangle_complex());

    // 0-form with insufficient data (only 1 value, but 3 vertices needed)
    let data0 = CausalTensor::new(vec![1.0], vec![1]).unwrap();
    // This should now fail validation
    let topo0_result = Topology::new(complex.clone(), 0, data0, 0);
    let msg = topo0_result.unwrap_err().to_string();
    assert!(msg.contains("data length 1 does not match skeleton size 3 for grade 0"));
}

#[test]
fn test_topology_cup_product_missing_data_other() {
    let complex = Arc::new(create_triangle_complex());

    // 0-form with correct data
    let data0 = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();
    let _topo0 = Topology::new(complex.clone(), 0, data0, 0).unwrap();

    // 1-form with insufficient data (only 1 value, but 3 edges needed)
    let data1 = CausalTensor::new(vec![0.5], vec![1]).unwrap();
    // This should now fail validation
    let topo1_result = Topology::new(complex.clone(), 1, data1, 0);
    let msg = topo1_result.unwrap_err().to_string();
    assert!(msg.contains("data length 1 does not match skeleton size 3 for grade 1"));
}

#[test]
fn test_topology_cup_product_rejects_complex_mismatch() {
    // Two distinct Arc-allocated complexes — same shape but different identity.
    let complex_a = Arc::new(create_triangle_complex());
    let complex_b = Arc::new(create_triangle_complex());

    let data_a = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();
    let data_b = CausalTensor::new(vec![0.5, 1.5, 2.5], vec![3]).unwrap();
    let topo_a = Topology::new(complex_a, 0, data_a, 0).unwrap();
    let topo_b = Topology::new(complex_b, 1, data_b, 0).unwrap();

    let err = topo_a.cup_product(&topo_b).unwrap_err();
    assert!(err.to_string().contains("Complex Mismatch"));
}

#[test]
fn test_topology_cup_product_overflow_grade_is_rejected() {
    // A triangle complex has max simplex dimension 2, so 2 ⌣ 1 lands in grade 3, which the
    // complex does not have.
    let complex = Arc::new(create_triangle_complex());

    let data2 = CausalTensor::new(vec![7.0], vec![1]).unwrap();
    let topo2 = Topology::new(complex.clone(), 2, data2, 0).unwrap();

    let data1 = CausalTensor::new(vec![0.5, 1.5, 2.5], vec![3]).unwrap();
    let topo1 = Topology::new(complex.clone(), 1, data1, 0).unwrap();

    let err = topo2.cup_product(&topo1).unwrap_err();
    assert!(err.to_string().contains("maximum dimension"), "{err}");
}

#[test]
fn test_topology_cup_product_tolerates_a_complex_missing_a_face() {
    use deep_causality_linear::CsrMatrix;
    use deep_causality_topology::{Simplex, SimplicialComplex, Skeleton};

    // Triangle simplex: (0, 1, 2). 1-skeleton intentionally only contains (0, 1) and
    // (0, 2) — leaving (1, 2) missing.
    let vertices = vec![
        Simplex::new(vec![0]),
        Simplex::new(vec![1]),
        Simplex::new(vec![2]),
    ];
    let edges = vec![Simplex::new(vec![0, 1]), Simplex::new(vec![0, 2])];
    let faces = vec![Simplex::new(vec![0, 1, 2])];
    let skel = vec![
        Skeleton::new(0, vertices),
        Skeleton::new(1, edges),
        Skeleton::new(2, faces),
    ];

    let d1 =
        CsrMatrix::from_triplets(3, 2, &[(1, 0, 1i8), (0, 0, -1), (2, 1, 1), (0, 1, -1)]).unwrap();
    let d2: CsrMatrix<i8> = CsrMatrix::with_capacity(2, 1, 0);

    let complex: SimplicialComplex<f64> =
        SimplicialComplex::new(skel, vec![d1, d2], vec![], Vec::new());
    let complex = Arc::new(complex);

    let data0 = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();
    let data2 = CausalTensor::new(vec![7.0], vec![1]).unwrap();
    let topo0 = Topology::new(complex.clone(), 0, data0, 0).unwrap();
    let topo2 = Topology::new(complex.clone(), 2, data2, 0).unwrap();

    // 1 ⌣ 1 → r = 2, summing over 2-simplices. For (0,1,2) the front face [0,1] is present in the
    // 1-skeleton and the back face [1,2] is missing, so this complex is malformed.
    //
    // A split whose partner is absent contributes zero. A lattice complex with a non-periodic axis
    // relies on this at its boundary, and the simplicial case shares the rule.
    let data1 = CausalTensor::new(vec![0.5, 1.5], vec![2]).unwrap();
    let topo1a = Topology::new(complex.clone(), 1, data1.clone(), 0).unwrap();
    let topo1b = Topology::new(complex.clone(), 1, data1, 0).unwrap();

    let out = topo1a
        .cup_product(&topo1b)
        .expect("the shared body skips an absent partner rather than failing");
    assert_eq!(out.grade(), 2);
    assert!(
        out.data().as_slice().iter().all(|v| *v == 0.0),
        "a split with no partner must contribute zero"
    );

    drop(topo0);
    drop(topo2);
}
