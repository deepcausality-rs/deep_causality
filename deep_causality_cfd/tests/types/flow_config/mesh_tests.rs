/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for `Mesh` constructors and `materialize`/`manifold`, including the metric `Grading`
//! (cosine-graded edge lengths) path that the marching cases do not exercise directly.

use deep_causality_cfd::{Body, Grading, Mesh};
use deep_causality_topology::ChainComplex;

#[test]
fn test_periodic_cube_materializes() {
    // n^3 vertices on a fully periodic torus.
    let manifold = Mesh::<3, f64>::periodic_cube(4)
        .manifold()
        .expect("materializes");
    assert_eq!(manifold.complex().num_cells(0), 4 * 4 * 4);
}

#[test]
fn test_torus_alias_matches_periodic_cube() {
    let cube = Mesh::<2, f64>::periodic_cube(6).manifold().expect("cube");
    let torus = Mesh::<2, f64>::torus(6).manifold().expect("torus");
    assert_eq!(cube.complex().num_cells(0), torus.complex().num_cells(0));
}

#[test]
fn test_box_domain_and_channel_materialize() {
    assert!(Mesh::<2, f64>::box_domain([5, 7]).manifold().is_ok());
    assert!(Mesh::<2, f64>::channel([8, 4]).manifold().is_ok());
    // 1-D channel still sets the streamwise axis periodic without panicking.
    assert!(Mesh::<1, f64>::channel([8]).manifold().is_ok());
}

#[test]
fn test_spacing_is_applied() {
    // A non-unit spacing materializes; the manifold shape is unchanged.
    let manifold = Mesh::<2, f64>::box_domain([4, 4])
        .spacing(0.25)
        .manifold()
        .expect("materializes");
    assert_eq!(manifold.complex().num_cells(0), 4 * 4);
    let metric = manifold.metric().expect("a metric-bearing manifold");
    assert_eq!(metric.axis_lengths(), Some([0.25, 0.25]));
}

#[test]
fn test_cosine_graded_metric_materializes() {
    // The cosine grading varies edge lengths along axis 0; structure is unchanged so the
    // manifold still materializes, exercising the `base_geometry` graded branch.
    let grading = Grading::cosine(0, 0.2_f64);
    let manifold = Mesh::<2, f64>::torus(8)
        .graded(grading)
        .manifold()
        .expect("graded mesh materializes");
    assert_eq!(manifold.complex().num_cells(0), 8 * 8);
    // The first edge of axis 0 is h(1 + amp), the opposite one h(1 - amp), and each of the 8 lines
    // keeps the total length 8h.
    let metric = manifold.metric().expect("a metric-bearing manifold");
    let along: Vec<(usize, f64)> = manifold
        .complex()
        .iter_cells(1)
        .enumerate()
        .filter(|(_, cell)| cell.orientation() == 1)
        .map(|(i, cell)| (cell.position()[0], metric.edge_length_at(i).unwrap()))
        .collect();
    let at = |pos: usize| along.iter().find(|(p, _)| *p == pos).unwrap().1;
    assert!((at(0) - 1.2).abs() < 1e-12 && (at(4) - 0.8).abs() < 1e-12);
    let total: f64 = along.iter().map(|(_, l)| l).sum();
    assert!((total - 64.0).abs() < 1e-9, "{total}");
    // Grading is Copy/Debug.
    let _copy = grading;
    assert!(format!("{grading:?}").contains("Cosine"));
}

#[test]
fn test_immersed_body_materializes_cut_cells() {
    // An immersed disk drives the cut-cell branch of `materialize`.
    let body = Body::disk([4.0_f64, 4.0], 1.5).merge_floor(0.25);
    let manifold = Mesh::<2, f64>::box_domain([8, 8])
        .immersed(body)
        .manifold()
        .expect("immersed mesh materializes");
    assert_eq!(manifold.complex().num_cells(0), 8 * 8);
    assert!(format!("{body:?}").contains("Body"));
}

#[test]
fn test_mesh_is_clone_debug() {
    let mesh = Mesh::<2, f64>::periodic_cube(4);
    let cloned = mesh.clone();
    assert!(cloned.manifold().is_ok());
    assert!(format!("{mesh:?}").contains("Mesh"));
}

// ── The cut-cell registry the diagnostics read must match the one the run marches ──

#[test]
fn test_cut_registry_follows_the_graded_metric() {
    // `from_primitive` derives node coordinates from the geometry it is handed, so a graded mesh
    // cuts the body at different places than a uniform one. `cut_registry` built its base with
    // `uniform(spacing)` while `materialize` used the graded base, so the surface-force diagnostics
    // integrated over a body the march never saw. Both now derive it through `base_geometry`;
    // that they agree is a crate-internal invariant (`materialize` is crate-private), so what this
    // test pins is the publicly observable half: the registry honours the grading at all.
    let body = Body::disk([4.0_f64, 4.0], 1.5).merge_floor(0.25);
    let cut_count = |m: Mesh<2, f64>| {
        m.cut_registry()
            .expect("registry builds")
            .expect("the mesh carries a body")
            .iter()
            .filter(|(_, c)| c.class().is_cut())
            .count()
    };

    let uniform = cut_count(Mesh::box_domain([16, 16]).spacing(0.5).immersed(body));
    let graded = cut_count(
        Mesh::box_domain([16, 16])
            .spacing(0.5)
            .graded(Grading::cosine(1, 0.3_f64))
            .immersed(body),
    );

    assert_ne!(
        uniform, graded,
        "a graded metric moves the cut pattern; an equal count means cut_registry ignored the \
         grading and rebuilt on a uniform base"
    );
}

#[test]
fn test_cut_registry_removes_the_area_of_the_disk() {
    for h in [1.0_f64, 0.25] {
        let mesh = Mesh::<2, f64>::box_domain([16, 16])
            .spacing(h)
            .immersed(Body::disk([8.0 * h, 7.5 * h], 3.2 * h));
        let registry = mesh.cut_registry().expect("builds").expect("a body");
        let solid: f64 = registry
            .iter()
            .map(|(_, c)| c.full_volume() - c.fluid_volume())
            .sum();
        let disk = core::f64::consts::PI * (3.2 * h) * (3.2 * h);
        assert!((solid / disk - 1.0).abs() < 1e-9, "{solid} against {disk}");
    }
}

#[test]
fn test_mesh_refuses_settings_without_a_geometry() {
    let nan = f64::NAN;
    let base = || Mesh::<2, f64>::box_domain([8, 8]);
    let disk = |x: f64, r: f64| Body::disk([x, 4.0], r);
    let bad = [
        ("zero spacing", base().spacing(0.0)),
        ("negative spacing", base().spacing(-1.0)),
        ("NaN spacing", base().spacing(nan)),
        ("empty axis", Mesh::box_domain([8, 0])),
        ("grading axis", base().graded(Grading::cosine(2, 0.1))),
        ("unit amplitude", base().graded(Grading::cosine(0, 1.0))),
        ("amplitude", base().graded(Grading::cosine(0, -1.5))),
        ("NaN amplitude", base().graded(Grading::cosine(0, nan))),
        ("zero radius", base().immersed(disk(4.0, 0.0))),
        ("NaN radius", base().immersed(disk(4.0, nan))),
        ("NaN centre", base().immersed(disk(nan, 1.5))),
        (
            "merge floor",
            base().immersed(disk(4.0, 1.5).merge_floor(1.5)),
        ),
        (
            "NaN merge floor",
            base().immersed(disk(4.0, 1.5).merge_floor(nan)),
        ),
    ];
    for (what, mesh) in bad {
        assert!(mesh.manifold().is_err(), "manifold: {what}");
        assert!(mesh.cut_registry().is_err(), "cut_registry: {what}");
    }
}

#[test]
fn test_channel_is_periodic_along_the_stream_only() {
    let edges = |mesh: Mesh<2, f64>| mesh.manifold().unwrap().complex().num_cells(1);
    assert_eq!(edges(Mesh::channel([8, 4])), 8 * 4 + 8 * 3);
    assert_eq!(edges(Mesh::box_domain([8, 4])), 7 * 4 + 8 * 3);
}

#[test]
fn test_mesh_refuses_a_lattice_beyond_the_address_space_or_the_memory() {
    // 2^64 vertices; a count that fits whose sum over the grades does not; a slab of 2^61 bytes.
    for shape in [[1 << 32, 1 << 32], [1 << 31, 1 << 31], [1 << 28, 1 << 28]] {
        for mesh in [
            Mesh::<2, f64>::box_domain(shape),
            Mesh::new(shape, [true; 2]),
        ] {
            assert!(mesh.manifold().is_err(), "{shape:?}");
        }
    }
    let body = Body::disk([4.0, 4.0], 1.5);
    let huge = Mesh::<2, f64>::box_domain([1 << 32, 1 << 32]).immersed(body);
    assert!(huge.cut_registry().is_err());
}

#[test]
fn test_mesh_refuses_a_graded_edge_length_that_rounds_to_zero() {
    // The shortest edge is h·(1 − 0.75): a quarter of the smallest subnormal rounds to zero.
    let graded = |h: f64| {
        Mesh::<2, f64>::periodic_cube(4)
            .spacing(h)
            .graded(Grading::cosine(0, 0.75))
    };
    assert!(graded(0.1).manifold().is_ok());
    let err = graded(f64::from_bits(1)).manifold().unwrap_err();
    assert!(err.to_string().contains("graded edge length"), "{err}");
}
