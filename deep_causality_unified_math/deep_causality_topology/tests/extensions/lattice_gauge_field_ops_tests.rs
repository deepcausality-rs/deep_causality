/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! The inherent operations of `LatticeGaugeFieldOps` on fields whose links differ from each other
//! and are not multiples of the identity.

use deep_causality_num_complex::Complex;
use deep_causality_topology::{
    ChainComplex, GaugeGroup, LatticeComplex, LatticeGaugeField, LatticeGaugeFieldOps,
    LinkVariable, TopologyError, TopologyErrorEnum,
};
use std::collections::HashMap;
use std::sync::Arc;

/// A group with 2x2 matrices, so that a link has off-diagonal elements.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct TestGroup;
impl GaugeGroup for TestGroup {
    const LIE_ALGEBRA_DIM: usize = 3;
    const IS_ABELIAN: bool = false;

    fn matrix_dim() -> usize {
        2
    }
    fn name() -> &'static str {
        "TestGroup"
    }
}

const D: usize = 2;

type C = Complex<f64>;
type Field = LatticeGaugeField<TestGroup, D, C, f64>;
type Ops = LatticeGaugeFieldOps<TestGroup, D, f64>;

/// Matrix element `slot` of link number `link`. All of them are different.
fn element(link: usize, slot: usize, scale: f64) -> C {
    Complex::new((4 * link + slot) as f64 * scale, slot as f64 - scale)
}

fn field(shape: [usize; D], periodic: [bool; D], beta: f64, scale: f64) -> Field {
    let lattice = Arc::new(LatticeComplex::new(shape, periodic));
    let links = lattice
        .iter_cells(1)
        .enumerate()
        .map(|(i, edge)| {
            let data = (0..4).map(|slot| element(i, slot, scale)).collect();
            (edge, LinkVariable::from_matrix_unchecked(data))
        })
        .collect();
    LatticeGaugeField::from_links_unchecked(lattice, links, beta, ())
}

/// Asserts that `field` holds `expected(link, slot)` on every link of its lattice.
fn assert_links(field: &Field, expected: impl Fn(usize, usize) -> C) {
    assert_eq!(field.num_links(), field.lattice().num_cells(1));
    for (i, edge) in field.lattice().iter_cells(1).enumerate() {
        let link = field.link(&edge).expect("every edge carries a link");
        let want: Vec<C> = (0..4).map(|slot| expected(i, slot)).collect();
        assert_eq!(link.as_slice(), want, "link {i}");
    }
}

#[test]
fn test_new_and_display() {
    let ops = LatticeGaugeFieldOps::<TestGroup, D, f64>::new();
    assert_eq!(format!("{ops}"), "LatticeGaugeFieldOps<TestGroup, 2D>");
}

#[test]
fn test_map_field_maps_every_element_of_every_link() {
    let source = field([2, 3], [true, false], 1.5, 1.0);
    let mapped = Ops::map_field(source, |x: C| x * x + Complex::new(0.0, 1.0));

    assert_eq!(*mapped.beta(), 1.5, "the coupling is not a matrix element");
    assert_eq!(mapped.lattice().shape(), &[2, 3]);
    assert_eq!(mapped.lattice().periodic(), &[true, false]);
    assert_links(&mapped, |i, slot| {
        let x = element(i, slot, 1.0);
        x * x + Complex::new(0.0, 1.0)
    });
}

/// `map(id) = id` and `map(g) ∘ map(f) = map(g ∘ f)`.
#[test]
fn test_map_field_satisfies_the_functor_laws() {
    let source = || field([2, 3], [true, true], 1.5, 1.0);
    let f = |x: C| x * x;
    let g = |x: C| x - Complex::new(1.0, 2.0);

    assert_links(&Ops::map_field(source(), |x: C| x), |i, slot| {
        element(i, slot, 1.0)
    });
    let composed = Ops::map_field(source(), |x| g(f(x)));
    let stepwise = Ops::map_field(Ops::map_field(source(), f), g);
    for edge in composed.lattice().iter_cells(1) {
        let (a, b) = (composed.link(&edge), stepwise.link(&edge));
        assert_eq!(
            a.expect("a link").as_slice(),
            b.expect("a link").as_slice(),
            "{edge:?}"
        );
    }
}

#[test]
fn test_scale_field() {
    // A factor with an imaginary part, so that the product is a complex one.
    let factor = Complex::new(0.5, -2.0);
    let scaled = Ops::scale_field(field([2, 3], [true, false], 1.5, 1.0), factor);

    assert_eq!(*scaled.beta(), 1.5);
    assert_links(&scaled, |i, slot| element(i, slot, 1.0) * factor);
}

#[test]
fn test_zip_with_pairs_links_and_elements_in_order() {
    // Subtraction is not symmetric, so exchanging the two fields shows.
    let a = field([2, 3], [true, false], 1.5, 1.0);
    let b = field([2, 3], [true, false], 2.5, 3.0);

    let difference = Ops::zip_with(&a, &b, |x, y| *x - *y).expect("equal lattices");

    assert_eq!(*difference.beta(), 1.5, "the coupling of the first field");
    assert_links(&difference, |i, slot| {
        element(i, slot, 1.0) - element(i, slot, 3.0)
    });
}

#[test]
fn test_zip_with_lattice_mismatch() {
    // An open lattice and a periodic one of the same shape have different link sets, one
    // contained in the other, so the order of the arguments matters to a check that misses this.
    let torus = field([2, 3], [true, true], 1.0, 1.0);
    let open = field([2, 3], [false, false], 1.0, 1.0);
    let turned = field([3, 2], [true, true], 1.0, 1.0);

    for (a, b) in [
        (&torus, &open),
        (&open, &torus),
        (&torus, &turned),
        (&turned, &torus),
    ] {
        let zipped = Ops::zip_with(a, b, |x, y| *x + *y);
        assert!(matches!(
            zipped,
            Err(TopologyError(TopologyErrorEnum::LatticeGaugeError(msg)))
                if msg.contains("LatticeComplex mismatch")
        ));
    }
}

#[test]
fn test_zip_with_missing_link() {
    let complete = field([2, 3], [true, true], 1.0, 1.0);
    let without_links: Field = LatticeGaugeField::from_links_unchecked(
        complete.lattice_arc().clone(),
        HashMap::new(),
        1.0,
        (),
    );

    let zipped = Ops::zip_with(&complete, &without_links, |x, y| *x + *y);
    assert!(matches!(
        zipped,
        Err(TopologyError(TopologyErrorEnum::LatticeGaugeError(msg)))
            if msg.contains("Missing link")
    ));
}

#[test]
fn test_identity_field_puts_the_unit_matrix_on_every_link() {
    let lattice = Arc::new(LatticeComplex::new([2, 3], [true, false]));
    let identity: Field = Ops::identity_field(lattice, 2.5).expect("a matrix group of dimension 2");

    assert_eq!(*identity.beta(), 2.5);
    assert_links(&identity, |_, slot| {
        Complex::new(if slot == 0 || slot == 3 { 1.0 } else { 0.0 }, 0.0)
    });
}
