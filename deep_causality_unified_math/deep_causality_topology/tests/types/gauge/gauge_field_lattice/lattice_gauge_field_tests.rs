/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests for LatticeGaugeField type.
//!
//! Covers constructors, link access, the source, and the generic paths for a 4x4 group.

use deep_causality_num_complex::Complex;
use deep_causality_stats::Xoshiro256;
use deep_causality_topology::{
    CellularComplex, ChainComplex, LatticeCell, LatticeComplex, LatticeGaugeField, LinkVariable,
    SU2, U1,
};
use std::collections::HashMap;
use std::sync::Arc;

// ============================================================================
// Test Helpers
// ============================================================================

/// Create a small 2x2 lattice for testing
fn create_test_lattice() -> Arc<LatticeComplex<2, f64>> {
    Arc::new(LatticeComplex::new([2, 2], [true, true]))
}

/// Every base position in the shape, row-major (last axis fastest).
fn all_positions<const D: usize>(shape: [usize; D]) -> Vec<[usize; D]> {
    let total: usize = shape.iter().product();
    (0..total)
        .map(|mut site| {
            let mut pos = [0usize; D];
            for d in (0..D).rev() {
                pos[d] = site % shape[d];
                site /= shape[d];
            }
            pos
        })
        .collect()
}

/// `set_link` on every candidate `(position, direction)` of the shape stores exactly the
/// lattice's edges: a candidate leaving the lattice across a non-periodic axis is ignored.
fn assert_set_link_stores_only_lattice_edges<const D: usize>(
    shape: [usize; D],
    periodic: [bool; D],
) {
    let lattice = Arc::new(LatticeComplex::<D, f64>::new(shape, periodic));
    let edges: std::collections::HashSet<LatticeCell<D>> = lattice.cells(1).collect();
    let phase: LinkVariable<U1, Complex<f64>, f64> = LinkVariable::from_phase(0.7);

    for pos in all_positions(shape) {
        for mu in 0..D {
            let candidate = LatticeCell::edge(pos, mu);
            let mut field: LatticeGaugeField<U1, D, Complex<f64>, f64> =
                LatticeGaugeField::identity(lattice.clone(), 6.0);
            field.set_link(candidate.clone(), phase.clone());

            assert_eq!(
                field.num_links(),
                edges.len(),
                "set_link({candidate:?}) changed the link count on {shape:?} {periodic:?}"
            );
            assert_eq!(
                field.link(&candidate).is_some(),
                edges.contains(&candidate),
                "{candidate:?} on {shape:?} {periodic:?}"
            );
            if edges.contains(&candidate) {
                let stored = field.link(&candidate).map(|l| l.as_slice()[0]);
                assert_eq!(stored, Some(phase.as_slice()[0]));
            }
        }
    }
}

#[test]
fn test_set_link_ignores_edges_leaving_open_boundaries() {
    assert_set_link_stores_only_lattice_edges([3, 4], [false, false]);
    assert_set_link_stores_only_lattice_edges([3, 4], [true, false]);
    assert_set_link_stores_only_lattice_edges([3, 4], [false, true]);
    assert_set_link_stores_only_lattice_edges([2, 3, 4], [false, true, false]);
}

#[test]
fn test_try_from_links_rejects_key_that_is_not_an_edge() {
    // Open along axis 0 only: [3, 1] is the last site on axis 0, so its axis-0 edge would leave
    // the lattice.
    let lattice: Arc<LatticeComplex<2, f64>> = Arc::new(LatticeComplex::new([3, 4], [false, true]));
    let edges: Vec<LatticeCell<2>> = lattice.cells(1).collect();
    let full: HashMap<_, LinkVariable<U1, Complex<f64>, f64>> = edges
        .iter()
        .map(|e| (e.clone(), LinkVariable::identity()))
        .collect();

    let replacements = [
        LatticeCell::edge([2, 1], 0), // leaves the lattice across the open axis
        LatticeCell::edge([5, 1], 1), // position outside the shape
        LatticeCell::vertex([1, 1]),  // a 0-cell
    ];
    for bogus in replacements {
        let mut links = full.clone();
        links.remove(&edges[3]);
        links.insert(bogus.clone(), LinkVariable::identity());
        assert_eq!(links.len(), lattice.num_cells(1));

        let result: Result<LatticeGaugeField<U1, 2, Complex<f64>, f64>, _> =
            LatticeGaugeField::try_from_links(lattice.clone(), links, 1.0);
        assert!(result.is_err(), "accepted a map keyed by {bogus:?}");
    }

    let result: Result<LatticeGaugeField<U1, 2, Complex<f64>, f64>, _> =
        LatticeGaugeField::try_from_links(lattice.clone(), full, 1.0);
    let field = result.expect("a map keyed by exactly the lattice's edges is accepted");
    assert_eq!(field.num_links(), lattice.num_cells(1));
}

#[test]
fn test_link_iteration_order_is_site_major() {
    // Non-square and mixed periodicity, so row-major and column-major orders differ and the
    // open axis drops its last-site edges.
    let shape = [2, 3];
    let lattice: Arc<LatticeComplex<2, f64>> = Arc::new(LatticeComplex::new(shape, [true, false]));
    let field: LatticeGaugeField<U1, 2, Complex<f64>, f64> =
        LatticeGaugeField::identity(lattice.clone(), 6.0);

    let expected: Vec<LatticeCell<2>> = all_positions(shape)
        .into_iter()
        .flat_map(|pos| (0..2).map(move |mu| LatticeCell::edge(pos, mu)))
        .filter(|e| !(e.orientation() == 2 && e.position()[1] == 2))
        .collect();

    assert_eq!(field.link_cells(), expected);
    let iterated: Vec<LatticeCell<2>> = field.iter_links().map(|(c, _)| c).collect();
    assert_eq!(iterated, expected);
    // The documented difference from the complex's own direction-major order.
    assert_ne!(expected, lattice.cells(1).collect::<Vec<_>>());
}

#[test]
fn test_lattice_gauge_field_beta_owned() {
    let lattice = create_test_lattice();
    let field: LatticeGaugeField<U1, 2, Complex<f64>, f64> =
        LatticeGaugeField::identity(lattice, 7.0);
    let beta = field.beta_owned();
    assert!((beta - 7.0).abs() < 1e-10);
}

// =============================================================================
// Coverage: source() / source_mut() / replace_source() / with_source()
// =============================================================================

#[test]
fn test_lattice_gauge_field_source_accessors() {
    use std::collections::HashMap;
    let lattice = create_test_lattice();
    let mut links: HashMap<_, LinkVariable<U1, Complex<f64>, f64>> = HashMap::new();
    for cell in lattice.cells(1) {
        links.insert(cell, LinkVariable::try_identity().unwrap());
    }

    // Construct with a non-trivial source value (an i32 counter).
    let mut field: LatticeGaugeField<U1, 2, Complex<f64>, f64, i32> =
        LatticeGaugeField::from_links_unchecked(lattice, links, 2.0, 42);

    assert_eq!(*field.source(), 42);

    *field.source_mut() = 7;
    assert_eq!(*field.source(), 7);

    let old = field.replace_source(99);
    assert_eq!(old, 7);
    assert_eq!(*field.source(), 99);
}

#[test]
fn test_lattice_gauge_field_with_source_transforms_type() {
    use std::collections::HashMap;
    let lattice = create_test_lattice();
    let mut links: HashMap<_, LinkVariable<U1, Complex<f64>, f64>> = HashMap::new();
    for cell in lattice.cells(1) {
        links.insert(cell, LinkVariable::try_identity().unwrap());
    }

    let field: LatticeGaugeField<U1, 2, Complex<f64>, f64> =
        LatticeGaugeField::from_links_unchecked(lattice, links, 2.0, ());

    // Attach an i32 source — the type changes from () to i32.
    let attached: LatticeGaugeField<U1, 2, Complex<f64>, f64, i32> = field.with_source(123);
    assert_eq!(*attached.source(), 123);
    assert!((*attached.beta() - 2.0_f64).abs() < 1e-12);
}

/// SU(4) with every default of the trait.
#[derive(Debug, Clone)]
struct SU4;

impl deep_causality_topology::GaugeGroup for SU4 {
    const LIE_ALGEBRA_DIM: usize = 15;
    const IS_ABELIAN: bool = false;

    fn name() -> &'static str {
        "SU(4)"
    }
}

#[test]
fn test_four_by_four_group_supports_random_start_sweep_smearing_and_flow() {
    use deep_causality_topology::{FlowMethod, FlowParams, SmearingParams};

    let lattice = create_test_lattice();
    let mut rng = Xoshiro256::from_seed(3);
    let mut field: LatticeGaugeField<SU4, 2, Complex<f64>, f64> =
        LatticeGaugeField::try_random(lattice, 6.0, &mut rng).expect("hot start for a 4x4 group");

    let rate = field
        .try_metropolis_sweep(0.2, &mut rng)
        .expect("sweep for a 4x4 group");
    assert!((0.0..=1.0).contains(&rate));

    let smeared = field
        .try_smear(&SmearingParams::ape_default())
        .expect("smearing for a 4x4 group");
    let params = FlowParams {
        epsilon: 0.01,
        t_max: 0.02,
        method: FlowMethod::RungeKutta3,
    };
    let flowed = smeared.try_flow(&params).expect("flow for a 4x4 group");

    // Every link stays in SU(4): U†U = I and det U = 1.
    for (_, u) in flowed.iter_links() {
        let udu = u.dagger().mul(u);
        for i in 0..4 {
            for j in 0..4 {
                let want = if i == j { 1.0 } else { 0.0 };
                assert!((udu.as_slice()[i * 4 + j] - Complex::new(want, 0.0)).norm() < 1e-9);
            }
        }
        assert!((u.determinant() - Complex::new(1.0, 0.0)).norm() < 1e-9);
    }
}

#[test]
fn test_gauge_transform_uses_one_element_per_site() {
    use std::cell::Cell;

    // A closure that returns a different element on every call. A gauge transformation must
    // still use one element per site, or plaquettes change.
    let lattice: Arc<LatticeComplex<2, f64>> = Arc::new(LatticeComplex::new([3, 4], [true, true]));
    let mut rng = Xoshiro256::from_seed(9);
    let mut field: LatticeGaugeField<U1, 2, Complex<f64>, f64> =
        LatticeGaugeField::try_random(lattice, 6.0, &mut rng).unwrap();
    let before: Vec<Complex<f64>> = (0..3)
        .flat_map(|x| (0..4).map(move |y| [x, y]))
        .map(|site| field.try_plaquette(&site, 0, 1).unwrap().as_slice()[0])
        .collect();

    let calls = Cell::new(0usize);
    field.gauge_transform(|_site| {
        calls.set(calls.get() + 1);
        LinkVariable::from_phase(0.37 * calls.get() as f64)
    });

    assert_eq!(calls.get(), 12, "one call per site");
    for (k, site) in (0..3).flat_map(|x| (0..4).map(move |y| [x, y])).enumerate() {
        let after = field.try_plaquette(&site, 0, 1).unwrap().as_slice()[0];
        assert!(
            (after - before[k]).norm() < 1e-12,
            "plaquette at {site:?} changed"
        );
    }
}

// ============================================================================
// Constructors and link access, on a 3x4 lattice with a different phase on every edge
// ============================================================================

type U1Field = LatticeGaugeField<U1, 2, Complex<f64>, f64>;
type U1Links = HashMap<LatticeCell<2>, LinkVariable<U1, Complex<f64>, f64>>;

/// The lattice, and the map that puts the phase `0.1 (k + 1)` on its `k`-th edge.
fn labelled_links() -> (Arc<LatticeComplex<2, f64>>, U1Links) {
    let lattice: Arc<LatticeComplex<2, f64>> = Arc::new(LatticeComplex::new([3, 4], [true, true]));
    let links = lattice
        .cells(1)
        .enumerate()
        .map(|(k, edge)| (edge, LinkVariable::from_phase(0.1 * (k + 1) as f64)))
        .collect();
    (lattice, links)
}

#[test]
fn test_identity_puts_the_unit_element_on_every_edge() {
    let (lattice, _) = labelled_links();
    let field: LatticeGaugeField<SU2, 2, Complex<f64>, f64> =
        LatticeGaugeField::try_identity(lattice.clone(), 5.5).expect("a valid group");
    assert_eq!(*field.beta(), 5.5);
    assert_eq!(field.num_links(), 24);
    for edge in lattice.cells(1) {
        assert_eq!(field.link(&edge), Some(&LinkVariable::identity()));
    }
    let same: LatticeGaugeField<SU2, 2, Complex<f64>, f64> =
        LatticeGaugeField::identity(lattice, 5.5);
    assert!(same.iter_links().eq(field.iter_links()));
}

#[test]
fn test_from_links_stores_each_link_at_its_edge() {
    let (lattice, links) = labelled_links();
    let checked: U1Field =
        LatticeGaugeField::try_from_links(lattice.clone(), links.clone(), 2.5).expect("all edges");
    let unchecked: U1Field =
        LatticeGaugeField::from_links_unchecked(lattice.clone(), links.clone(), 2.5, ());
    for field in [&checked, &unchecked] {
        assert_eq!(*field.beta(), 2.5);
        assert_eq!(field.num_links(), 24);
        assert!(!field.has_no_links());
        assert_eq!(field.lattice().shape(), &[3, 4]);
        assert!(Arc::ptr_eq(field.lattice_arc(), &lattice));
        for (edge, link) in &links {
            assert_eq!(field.link(edge), Some(link));
        }
    }
}

#[test]
fn test_try_from_links_rejects_a_missing_edge() {
    let (lattice, mut links) = labelled_links();
    links.remove(&LatticeCell::edge([1, 1], 0));
    let result: Result<U1Field, _> = LatticeGaugeField::try_from_links(lattice, links, 1.0);
    let message = result.unwrap_err().to_string();
    assert!(message.contains("expected 24, got 23"), "{message}");
}

#[test]
fn test_partial_field_counts_its_links() {
    let (lattice, mut links) = labelled_links();
    let kept = LatticeCell::edge([1, 1], 0);
    links.retain(|edge, _| *edge == kept);
    let one: U1Field = LatticeGaugeField::from_links_unchecked(lattice.clone(), links, 1.0, ());
    assert_eq!(one.num_links(), 1);
    assert!(!one.has_no_links());
    assert_eq!(one.link_cells(), [kept]);

    let none: U1Field = LatticeGaugeField::from_links_unchecked(lattice, HashMap::new(), 1.0, ());
    assert_eq!(none.num_links(), 0);
    assert!(none.has_no_links());
}

#[test]
fn test_set_link_and_link_mut_change_one_link() {
    let (lattice, links) = labelled_links();
    let mut field: U1Field =
        LatticeGaugeField::try_from_links(lattice, links.clone(), 1.0).unwrap();
    let (first, second) = (LatticeCell::edge([2, 1], 0), LatticeCell::edge([0, 3], 1));
    let new = LinkVariable::from_phase(-2.0);
    field.set_link(first.clone(), new.clone());
    *field.link_mut(&second).expect("an edge") = new.clone();
    for (edge, link) in &links {
        let want = if *edge == first || *edge == second {
            &new
        } else {
            link
        };
        assert_eq!(field.link(edge), Some(want), "{edge:?}");
    }
    assert!(field.link_mut(&LatticeCell::vertex([0, 0])).is_none());
}

#[test]
fn test_into_parts_indexes_links_by_site_and_direction() {
    let (lattice, links) = labelled_links();
    let field: U1Field = LatticeGaugeField::try_from_links(lattice, links.clone(), 8.0).unwrap();
    let (lattice, slots, beta) = field.into_parts();
    assert_eq!(lattice.shape(), &[3, 4]);
    assert_eq!(beta, 8.0);
    assert_eq!(slots.len(), 24);
    for (edge, link) in &links {
        let [x, y] = *edge.position();
        let mu = edge.orientation().trailing_zeros() as usize;
        assert_eq!(slots[(x * 4 + y) * 2 + mu].as_ref(), Some(link));
    }
}

#[test]
fn test_random_draws_a_group_element_for_every_edge() {
    let (lattice, _) = labelled_links();
    let draw = |seed| -> LatticeGaugeField<SU2, 2, Complex<f64>, f64> {
        let mut rng = Xoshiro256::from_seed(seed);
        LatticeGaugeField::try_random(lattice.clone(), 6.0, &mut rng).expect("a valid group")
    };
    let field = draw(1);
    assert_eq!(*field.beta(), 6.0);
    assert_eq!(field.num_links(), 24);
    let links: Vec<_> = field.iter_links().map(|(_, link)| link.clone()).collect();
    for (k, link) in links.iter().enumerate() {
        assert!((link.determinant() - Complex::new(1.0, 0.0)).norm() < 1e-14);
        assert!(links[..k].iter().all(|other| other != link));
    }

    let same: LatticeGaugeField<SU2, 2, Complex<f64>, f64> =
        LatticeGaugeField::random(lattice.clone(), 6.0, &mut Xoshiro256::from_seed(1));
    assert!(same.iter_links().eq(field.iter_links()));
    assert!(!draw(2).iter_links().eq(field.iter_links()));
}

#[test]
fn test_lattice_gauge_field_display() {
    let (lattice, links) = labelled_links();
    let field: U1Field = LatticeGaugeField::try_from_links(lattice, links, 6.5).unwrap();
    let text = field.to_string();
    assert!(text.starts_with("LatticeGaugeField<U(1), 2D, "), "{text}");
    assert!(text.ends_with("(links=24, β=6.5)"), "{text}");
}

#[test]
fn test_parameter_constructors() {
    use deep_causality_topology::{ActionCoeffs, SmearingParams};

    let ape = SmearingParams::<f64>::ape_default();
    assert_eq!((ape.alpha, ape.n_steps), (0.45, 10));
    let stout = SmearingParams::<f64>::stout_default();
    assert_eq!((stout.alpha, stout.n_steps), (0.12, 6));
    let custom = ActionCoeffs::<f64>::custom(0.6, 0.05);
    assert_eq!((custom.c0, custom.c1), (0.6, 0.05));
}
