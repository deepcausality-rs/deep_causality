/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_linear::CsrMatrix;
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::Hypergraph;

fn create_simple_hypergraph() -> Hypergraph<f64> {
    let incidence = CsrMatrix::from_triplets(3, 2, &[(0, 0, 1i8), (1, 0, 1)]).unwrap();

    let data = CausalTensor::new(vec![1.0, 2.0, 3.0], vec![3]).unwrap();
    Hypergraph::new(incidence, data, 2).unwrap()
}

#[test]
fn test_hypergraph_clone_shallow() {
    let hg = create_simple_hypergraph();
    let cloned = hg.clone_shallow();

    assert_eq!(cloned.num_nodes(), 3);
    assert_eq!(cloned.num_hyperedges(), 2);
    assert_eq!(cloned.incidence(), hg.incidence());
    assert_eq!(cloned.data(), hg.data());

    // The clone starts at node 0; the original keeps its focus.
    assert_eq!(cloned.cursor(), 0);
    assert_eq!(hg.cursor(), 2);
}
