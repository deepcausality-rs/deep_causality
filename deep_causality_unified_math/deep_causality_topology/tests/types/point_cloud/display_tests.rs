/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::PointCloud;

#[test]
fn test_point_cloud_display() {
    // Three points in two dimensions, so the two counts differ.
    let points = CausalTensor::new(vec![0.0, 1.0, 2.0, 3.0, 4.0, 5.0], vec![3, 2]).unwrap();
    let metadata = CausalTensor::new(vec![7.0, 8.0, 9.0], vec![3]).unwrap();
    let expected = format!(
        "PointCloud:\n  Number of Points: 3\n  Point Dimensions: 2\n  Points Data: {points}\n  Metadata Data: {metadata}\n"
    );
    let pc = PointCloud::new(points, metadata, 0).unwrap();

    assert_eq!(format!("{pc}"), expected);
}
