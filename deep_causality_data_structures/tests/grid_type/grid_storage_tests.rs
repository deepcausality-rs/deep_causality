/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use core::array::from_fn;
use std::panic::catch_unwind;

use deep_causality_data_structures::{ArrayGrid, ArrayType, Grid, PointIndex};

#[test]
fn test_grid_storage_dimensions() {
    const W: usize = 2;
    const H: usize = 3;
    const D: usize = 4;
    const T: usize = 5;

    // Test 1D Grid
    let grid_1d: ArrayGrid<i32, W, H, D, T> = ArrayGrid::new(ArrayType::Array1D);
    match grid_1d {
        ArrayGrid::ArrayGrid1D(g) => {
            assert_eq!(g.width(), None);
            assert_eq!(g.height().unwrap(), H);
            assert_eq!(g.depth(), None);
            assert_eq!(g.time(), None);
        }
        _ => panic!("Wrong grid type"),
    }

    // Test 2D Grid
    let grid_2d: ArrayGrid<i32, W, H, D, T> = ArrayGrid::new(ArrayType::Array2D);
    match grid_2d {
        ArrayGrid::ArrayGrid2D(g) => {
            assert_eq!(g.width().unwrap(), W);
            assert_eq!(g.height().unwrap(), H);
            assert_eq!(g.depth(), None);
            assert_eq!(g.time(), None);
        }
        _ => panic!("Wrong grid type"),
    }

    // Test 3D Grid
    let grid_3d: ArrayGrid<i32, W, H, D, T> = ArrayGrid::new(ArrayType::Array3D);
    match grid_3d {
        ArrayGrid::ArrayGrid3D(g) => {
            assert_eq!(g.width().unwrap(), W);
            assert_eq!(g.height().unwrap(), H);
            assert_eq!(g.depth().unwrap(), D);
            assert_eq!(g.time(), None);
        }
        _ => panic!("Wrong grid type"),
    }

    // Test 4D Grid
    let grid_4d: ArrayGrid<i32, W, H, D, T> = ArrayGrid::new(ArrayType::Array4D);
    match grid_4d {
        ArrayGrid::ArrayGrid4D(g) => {
            assert_eq!(g.width().unwrap(), W);
            assert_eq!(g.height().unwrap(), H);
            assert_eq!(g.depth().unwrap(), D);
            assert_eq!(g.time().unwrap(), T);
        }
        _ => panic!("Wrong grid type"),
    }
}

const W: usize = 2;
const H: usize = 3;
const D: usize = 4;
const C: usize = 5;

type TestGrid<T> = ArrayGrid<T, W, H, D, C>;

/// Each array type with its extents along x, y, z and t. A 1D grid spans `H` along x.
const LAYOUTS: [(ArrayType, [usize; 4]); 4] = [
    (ArrayType::Array1D, [H, 1, 1, 1]),
    (ArrayType::Array2D, [W, H, 1, 1]),
    (ArrayType::Array3D, [W, H, D, 1]),
    (ArrayType::Array4D, [W, H, D, C]),
];

/// Every point of a grid with the given extents.
fn points([nx, ny, nz, nt]: [usize; 4]) -> Vec<PointIndex> {
    let mut points = Vec::new();
    for t in 0..nt {
        for z in 0..nz {
            for y in 0..ny {
                for x in 0..nx {
                    points.push(PointIndex::new4d(x, y, z, t));
                }
            }
        }
    }
    points
}

#[test]
fn test_grid_default_values() {
    /// A type whose default differs from the zero of the integers.
    #[derive(Debug, Clone, Copy, PartialEq)]
    struct Seven(i32);
    impl Default for Seven {
        fn default() -> Self {
            Self(7)
        }
    }

    for (array_type, extents) in LAYOUTS {
        let grid = TestGrid::<Seven>::new(array_type);
        for p in points(extents) {
            assert_eq!(grid.get(p), Seven(7), "{grid} at {p}");
        }
    }
}

#[test]
fn test_grid_cells_are_independent() {
    for (array_type, extents) in LAYOUTS {
        let grid = TestGrid::<usize>::new(array_type);
        let points = points(extents);
        for (i, &p) in points.iter().enumerate() {
            grid.set(p, i + 1);
        }
        for (i, &p) in points.iter().enumerate() {
            assert_eq!(grid.get(p), i + 1, "{grid} at {p}");
        }
    }
}

#[test]
fn test_grid_axis_order_matches_the_array_layout() {
    // Each element spells its own coordinates in decimal digits: t, z, y, x.
    let array_1d: [usize; H] = from_fn(|x| x);
    let array_2d: [[usize; W]; H] = from_fn(|y| from_fn(|x| 10 * y + x));
    let array_3d: [[[usize; W]; H]; D] =
        from_fn(|z| from_fn(|y| from_fn(|x| 100 * z + 10 * y + x)));
    let array_4d: [[[[usize; W]; H]; D]; C] =
        from_fn(|t| from_fn(|z| from_fn(|y| from_fn(|x| 1000 * t + 100 * z + 10 * y + x))));
    let grids: [TestGrid<usize>; 4] = [
        ArrayGrid::ArrayGrid1D(Grid::new(array_1d)),
        ArrayGrid::ArrayGrid2D(Grid::new(array_2d)),
        ArrayGrid::ArrayGrid3D(Grid::new(array_3d)),
        ArrayGrid::ArrayGrid4D(Grid::new(array_4d)),
    ];

    for (grid, (_, extents)) in grids.iter().zip(LAYOUTS) {
        for p in points(extents) {
            let expected = 1000 * p.t + 100 * p.z + 10 * p.y + p.x;
            assert_eq!(grid.get(p), expected, "{grid} at {p}");
        }
    }
}

#[test]
fn test_grid_panics_one_past_each_extent() {
    for (dimension, (array_type, [nx, ny, nz, nt])) in LAYOUTS.into_iter().enumerate() {
        let past_end = [
            PointIndex::new4d(nx, 0, 0, 0),
            PointIndex::new4d(0, ny, 0, 0),
            PointIndex::new4d(0, 0, nz, 0),
            PointIndex::new4d(0, 0, 0, nt),
        ];
        for p in &past_end[..=dimension] {
            let get = catch_unwind(|| TestGrid::<u8>::new(array_type).get(*p));
            assert!(get.is_err(), "get at {p} in {array_type:?}");
            let set = catch_unwind(|| TestGrid::<u8>::new(array_type).set(*p, 1));
            assert!(set.is_err(), "set at {p} in {array_type:?}");
        }
    }
}

#[test]
fn test_grid_ignores_coordinates_above_its_dimension() {
    for (dimension, (array_type, _)) in LAYOUTS.into_iter().enumerate() {
        let grid = TestGrid::<u8>::new(array_type);
        // A point with coordinate 1 on the grid's own axes and 100 on the others.
        let [x, y, z, t] = [0, 1, 2, 3].map(|axis| if axis <= dimension { 1 } else { 100 });
        grid.set(PointIndex::new4d(x, y, z, t), 9);
        let [x, y, z, t] = [0, 1, 2, 3].map(|axis| usize::from(axis <= dimension));
        assert_eq!(grid.get(PointIndex::new4d(x, y, z, t)), 9, "{grid}");
    }
}
