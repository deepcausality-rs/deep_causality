/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Observables on configurations whose field strength is known in closed form.
//!
//! The constant-flux U(1) field on a periodic `L_μ x L_ν` plane carries the plaquette angle
//! `F = 2πk / (L_μ L_ν)` at every site, for an integer flux number `k`. Every loop is then
//! `exp(i F · area)`. Embedded as `diag(e^{iθ}, e^{-iθ})` it is a solution for SU(2) as well.

use deep_causality_num_complex::Complex;
use deep_causality_topology::{
    ActionCoeffs, ChainComplex, GaugeGroup, LatticeCell, LatticeComplex, LatticeGaugeField,
    LinkVariable, SU2, SU3, TopologyError, TopologyErrorEnum, U1,
};
use std::f64::consts::PI;
use std::sync::Arc;

type Field<G, const D: usize> = LatticeGaugeField<G, D, Complex<f64>, f64>;

const TOL: f64 = 1e-12;

fn phase(theta: f64) -> Complex<f64> {
    Complex::new(theta.cos(), theta.sin())
}

/// `diag(e^{iθ}, e^{-iθ}, 1, ...)`, or `e^{iθ}` for a 1x1 group.
fn abelian_link<G: GaugeGroup>(theta: f64) -> LinkVariable<G, Complex<f64>, f64> {
    let n = G::matrix_dim();
    let mut link = LinkVariable::identity();
    link.matrix_mut()[0] = phase(theta);
    if n > 1 {
        link.matrix_mut()[n + 1] = phase(-theta);
    }
    link
}

fn assert_close(got: f64, want: f64, what: &str) {
    assert!((got - want).abs() < TOL, "{what}: got {got}, want {want}");
}

/// A field whose link at `(site, μ)` has the angle `angle(site, μ)`.
fn from_angles<G: GaugeGroup, const D: usize>(
    lattice: LatticeComplex<D, f64>,
    beta: f64,
    angle: impl Fn(&[usize; D], usize) -> f64,
) -> Field<G, D> {
    let lattice = Arc::new(lattice);
    let mut field = Field::<G, D>::identity(lattice, beta);
    for edge in field.link_cells() {
        let mu = edge.orientation().trailing_zeros() as usize;
        let link = abelian_link(angle(edge.position(), mu));
        field.set_link(edge, link);
    }
    field
}

/// The angle of the link `(site, axis)` for flux `F` through every `(mu, nu)` plaquette.
///
/// `θ_ν = F x_μ`, with the seam `θ_μ = -F L_μ x_ν` on the last site of axis `μ`.
fn flux_angle(site: &[usize], axis: usize, (mu, nu): (usize, usize), f: f64, len_mu: usize) -> f64 {
    if axis == nu {
        f * site[mu] as f64
    } else if axis == mu && site[mu] + 1 == len_mu {
        -f * (len_mu * site[nu]) as f64
    } else {
        0.0
    }
}

/// Constant flux number `k` in the plane of a 2D torus.
fn flux_2d<G: GaugeGroup>(shape: [usize; 2], k: i32, beta: f64) -> (Field<G, 2>, f64) {
    let f = 2.0 * PI * f64::from(k) / (shape[0] * shape[1]) as f64;
    let field = from_angles(LatticeComplex::torus(shape), beta, |site, axis| {
        flux_angle(site, axis, (0, 1), f, shape[0])
    });
    (field, f)
}

/// Every site of the shape.
fn sites<const D: usize>(shape: [usize; D]) -> impl Iterator<Item = [usize; D]> {
    let total: usize = shape.iter().product();
    (0..total).map(move |mut k| {
        std::array::from_fn(|d| {
            let p = k % shape[d];
            k /= shape[d];
            p
        })
    })
}

#[test]
fn test_constant_flux_plaquettes_and_field_strength() {
    let shape = [4, 5];
    let (field, f) = flux_2d::<U1>(shape, 3, 1.0);
    for site in sites(shape) {
        let p = field.try_plaquette(&site, 0, 1).expect("a plaquette");
        assert!((p.as_slice()[0] - phase(f)).norm() < TOL, "{site:?}");
        // The reversed plaquette is the inverse, and so is its field strength.
        let q = field.try_plaquette(&site, 1, 0).expect("a plaquette");
        assert!((q.as_slice()[0] - phase(-f)).norm() < TOL, "{site:?}");

        let f01 = field.try_field_strength(&site, 0, 1).expect("in range");
        let f10 = field.try_field_strength(&site, 1, 0).expect("in range");
        assert!((f01.as_slice()[0] - Complex::new(0.0, f.sin())).norm() < TOL);
        assert!((f10.as_slice()[0] - Complex::new(0.0, -f.sin())).norm() < TOL);
        let f11 = field.try_field_strength(&site, 1, 1).expect("in range");
        assert_eq!(f11.as_slice()[0], Complex::new(0.0, 0.0));
    }
}

/// `field` has `ReTr U_loop / N = cos_part(area)`, with `cos_part` depending on the group only.
fn assert_loops_follow_the_area<G: GaugeGroup>(re_trace_over_n: impl Fn(f64) -> f64) {
    let shape = [4, 5];
    let beta = 2.5;
    let (field, f) = flux_2d::<G>(shape, 3, beta);
    let volume = 20.0;
    let s1 = 1.0 - re_trace_over_n(f);
    let s2 = 1.0 - re_trace_over_n(2.0 * f);
    let n = G::matrix_dim() as f64;

    assert_close(field.try_average_plaquette().unwrap(), 1.0 - s1, "<P>");
    assert_close(field.try_wilson_action().unwrap(), beta * volume * s1, "S");
    assert_close(
        field.try_plaquette_action(&[3, 4], 0, 1).unwrap(),
        beta * s1,
        "S_p",
    );
    // One plaquette per site: E = 2 Re Tr(1 - U).
    let energy = 2.0 * n * s1;
    assert_close(field.try_energy_density().unwrap(), energy, "E");
    assert_close(field.try_t2_energy(3.0).unwrap(), 9.0 * energy, "t^2 E");

    // One plaquette and two rectangles per site.
    let coeffs = ActionCoeffs::custom(0.7, -0.2);
    assert_close(
        field.try_improved_action(&coeffs).unwrap(),
        beta * volume * (0.7 * s1 - 0.2 * 2.0 * s2),
        "S_improved",
    );

    for site in sites(shape) {
        for (mu, nu) in [(0, 1), (1, 0)] {
            let rectangle = field.try_rectangle(&site, mu, nu).unwrap();
            assert_close(
                rectangle.re_trace() / G::matrix_dim() as f64,
                1.0 - s2,
                "1x2",
            );
            for (r, t) in [(1, 1), (1, 3), (2, 1), (3, 2), (4, 5), (6, 1)] {
                let got = field.try_wilson_loop(&site, mu, nu, r, t).unwrap();
                assert_close(got, re_trace_over_n(f * (r * t) as f64), "W(r,t)");
            }
        }
    }
}

#[test]
fn test_constant_flux_loops_follow_the_area() {
    assert_loops_follow_the_area::<U1>(f64::cos);
    assert_loops_follow_the_area::<SU2>(f64::cos);
    assert_loops_follow_the_area::<SU3>(|x| (1.0 + 2.0 * x.cos()) / 3.0);
}

/// The imaginary part fixes the orientation that the trace of a loop cannot see.
#[test]
fn test_rectangle_orientation() {
    let (field, f) = flux_2d::<U1>([4, 5], 1, 1.0);
    let long = field.try_rectangle(&[2, 3], 0, 1).unwrap().as_slice()[0];
    let wide = field.try_rectangle(&[2, 3], 1, 0).unwrap().as_slice()[0];
    assert!((long - phase(2.0 * f)).norm() < TOL);
    assert!((wide - phase(-2.0 * f)).norm() < TOL);
}

/// Flux numbers `k` in the `planes[0]` plane and `m` in the complementary one, on a torus with
/// four different sides.
fn double_flux<G: GaugeGroup>(
    shape: [usize; 4],
    planes: [(usize, usize); 2],
    [k, m]: [i32; 2],
) -> (Field<G, 4>, [f64; 2]) {
    let f = [(planes[0], k), (planes[1], m)]
        .map(|((mu, nu), k)| 2.0 * PI * f64::from(k) / (shape[mu] * shape[nu]) as f64);
    let field = from_angles(LatticeComplex::torus(shape), 1.0, |site, axis| {
        planes
            .iter()
            .zip(f)
            .map(|(plane, f)| flux_angle(site, axis, *plane, f, shape[plane.0]))
            .sum()
    });
    (field, f)
}

/// Two orthogonal constant fluxes carry `ε_{μνρσ} Tr F_μν F_ρσ = 8 sign Tr F_a F_b`, so
/// `Q = sign · V · sin F_a sin F_b / (4π²)`, where `sign` is that of the permutation
/// `(plane a, plane b)`.
#[test]
fn test_topological_charge_of_two_orthogonal_fluxes() {
    let shape = [3, 4, 5, 2];
    let volume = 120.0;
    for (planes, sign) in [
        ([(0, 1), (2, 3)], 1.0),
        ([(0, 2), (1, 3)], -1.0),
        ([(0, 3), (1, 2)], 1.0),
    ] {
        let (field, [fa, fb]) = double_flux::<U1>(shape, planes, [1, 2]);
        let want = sign * volume * fa.sin() * fb.sin() / (4.0 * PI * PI);
        assert!(want.abs() > 0.1, "the fixture has a charge");
        assert_close(field.try_topological_charge().unwrap(), want, "Q");
        assert_close(
            field.try_topological_charge_density(&[2, 3, 4, 1]).unwrap(),
            want / volume,
            "q",
        );

        // diag(θ, -θ) doubles the trace of a product of two field strengths.
        let (su2, _) = double_flux::<SU2>(shape, planes, [1, 2]);
        assert_close(su2.try_topological_charge().unwrap(), 2.0 * want, "Q SU(2)");
    }
}

/// `Q` tends to the product of the flux numbers as the lattice is refined, sign included:
/// `F_01 F_23 > 0` is the self-dual orientation, and reversing one flux reverses the charge.
#[test]
fn test_topological_charge_tends_to_an_integer() {
    let charge = |l: usize, fluxes: [i32; 2]| {
        let (field, _) = double_flux::<U1>([l; 4], [(0, 1), (2, 3)], fluxes);
        field.try_topological_charge().unwrap()
    };
    let deficit = |l: usize| 2.0 - charge(l, [1, 2]);
    let (coarse, fine) = (deficit(5), deficit(10));
    // F ~ 1/L², and sin F = F (1 - F²/6): halving the spacing divides the error by 2⁴.
    let order = (coarse / fine).log2();
    assert!(fine > 0.0 && fine < 0.01, "deficit {fine}");
    assert!((order - 4.0).abs() < 0.1, "order {order}");

    let reversed = charge(10, [-1, 2]);
    assert!((reversed + 2.0).abs() < 0.01, "charge {reversed}");
}

/// `E = 2 Σ_{μ<ν} Re Tr(1 - U_μν)` adds the planes and does not divide by `N`. For weak flux it is
/// the continuum density `½ Tr F_μν F_μν`, which is `F_a² + F_b²` per diagonal entry.
#[test]
fn test_energy_density_adds_the_planes() {
    fn check<G: GaugeGroup>(charged_entries: f64) {
        let shape = [3, 4, 5, 2];
        let (field, [fa, fb]) = double_flux::<G>(shape, [(0, 2), (1, 3)], [1, 1]);
        let want = 2.0 * charged_entries * ((1.0 - fa.cos()) + (1.0 - fb.cos()));
        assert!(want > 0.1, "the fixture has a field");
        assert_close(field.try_energy_density().unwrap(), want, "E");

        let (field, [fa, fb]) = double_flux::<G>([12; 4], [(0, 2), (1, 3)], [1, 1]);
        let continuum = charged_entries * (fa * fa + fb * fb);
        let ratio = field.try_energy_density().unwrap() / continuum;
        // 1 - cos F = F²/2 (1 - F²/12) with F = 2π/144.
        assert!((ratio - 1.0).abs() < 2e-4, "{}: ratio {ratio}", G::name());
    }
    check::<U1>(1.0);
    check::<SU2>(2.0);
    check::<SU3>(2.0);
}

/// Planes with different numbers of plaquettes: each is averaged over its own, so constant fluxes
/// give the density they have on a torus.
#[test]
fn test_energy_density_averages_every_plane_on_its_own() {
    let (f01, f12) = (0.4_f64, 0.9_f64);
    // 1 * 4 * 5 plaquettes in the plane (0, 1) and 2 * 4 * 5 in the plane (1, 2).
    let field: Field<U1, 3> = from_angles(
        LatticeComplex::new([2, 5, 5], [false, false, true]),
        1.0,
        |site, mu| match mu {
            1 => f01 * site[0] as f64,
            2 => f12 * site[1] as f64,
            _ => 0.0,
        },
    );
    let want = 2.0 * ((1.0 - f01.cos()) + (1.0 - f12.cos()));
    assert_close(field.try_energy_density().unwrap(), want, "E");
}

/// The plaquette `diag(e^{iα}, e^{iβ}, e^{-i(α+β)})` has the anti-Hermitian part
/// `i diag(sin α, sin β, -sin(α+β))`, whose trace is not zero; the field strength is without it.
#[test]
fn test_su3_field_strength_is_traceless() {
    let (alpha, beta) = (0.7_f64, 1.1_f64);
    let mut link = LinkVariable::<SU3, Complex<f64>, f64>::identity();
    for (i, angle) in [alpha, beta, -(alpha + beta)].into_iter().enumerate() {
        link.matrix_mut()[i * 4] = phase(angle);
    }
    let mut field: Field<SU3, 2> = Field::identity(Arc::new(LatticeComplex::torus([3, 3])), 1.0);
    field.set_link(LatticeCell::edge([0, 0], 0), link);

    let f = field.try_field_strength(&[0, 0], 0, 1).unwrap();
    let sines = [alpha.sin(), beta.sin(), -(alpha + beta).sin()];
    let mean = sines.iter().sum::<f64>() / 3.0;
    assert!(mean > 0.1, "the plaquette has a trace to subtract");
    for (i, sine) in sines.into_iter().enumerate() {
        let got = f.as_slice()[i * 4];
        assert!((got - Complex::new(0.0, sine - mean)).norm() < TOL, "{got}");
    }
    assert!(f.trace().norm() < TOL);
}

#[test]
fn test_topological_charge_is_zero_below_four_dimensions() {
    let (field, _) = flux_2d::<U1>([4, 5], 3, 1.0);
    assert_eq!(field.try_topological_charge_density(&[1, 1]).unwrap(), 0.0);
    assert_eq!(field.try_topological_charge().unwrap(), 0.0);
}

/// `P(x) = Re exp(i Σ_t α(t, x))` for every starting time, and the average over all sites.
#[test]
fn test_polyakov_loop_sums_the_temporal_angles() {
    let shape = [3, 4];
    let angle = |site: &[usize; 2], mu: usize| {
        let (x, y) = (site[0] as f64, site[1] as f64);
        if mu == 0 {
            0.1 + 0.2 * x + 0.05 * x * y
        } else {
            0.3 * x - 0.07 * y * y
        }
    };
    let field: Field<U1, 2> = from_angles(LatticeComplex::torus(shape), 1.0, angle);
    for dir in 0..2 {
        let line = |other: usize| {
            let total: f64 = (0..shape[dir])
                .map(|t| {
                    let mut site = [other; 2];
                    site[dir] = t;
                    angle(&site, dir)
                })
                .sum();
            total.cos()
        };
        for site in sites(shape) {
            let got = field.try_polyakov_loop(&site, dir).unwrap();
            assert_close(got, line(site[1 - dir]), "P(x)");
        }
        let lines = shape[1 - dir];
        let average = (0..lines).map(line).sum::<f64>() / lines as f64;
        assert_close(
            field.try_average_polyakov_loop(dir).unwrap(),
            average,
            "<P>",
        );
    }
}

// ============================================================================
// Open boundaries
// ============================================================================

fn assert_leaves_the_lattice<T: std::fmt::Debug>(result: Result<T, TopologyError>, message: &str) {
    match result {
        Err(TopologyError(TopologyErrorEnum::LatticeGaugeError(msg))) => {
            assert!(msg.contains(message), "{msg}");
        }
        other => panic!("expected a lattice error, got {other:?}"),
    }
}

/// On a lattice open along axis 0 the sums run over the plaquettes and rectangles that exist.
#[test]
fn test_sums_on_an_open_axis_run_over_existing_loops() {
    let shape = [4, 5];
    let (f, beta) = (0.6_f64, 1.5);
    let field: Field<U1, 2> = from_angles(
        LatticeComplex::new(shape, [false, true]),
        beta,
        |site, mu| if mu == 1 { f * site[0] as f64 } else { 0.0 },
    );
    assert_eq!(field.lattice().num_cells(2), 15);
    let s1 = 1.0 - f.cos();
    let s2 = 1.0 - (2.0 * f).cos();

    assert_close(field.try_wilson_action().unwrap(), beta * 15.0 * s1, "S");
    assert_close(field.try_average_plaquette().unwrap(), f.cos(), "<P>");
    assert_close(field.try_energy_density().unwrap(), 2.0 * s1, "E");
    // 3 * 5 rectangles two units long on the periodic axis, 2 * 5 on the open one.
    assert_close(
        field
            .try_improved_action(&ActionCoeffs::custom(0.7, -0.2))
            .unwrap(),
        beta * (0.7 * 15.0 * s1 - 0.2 * 25.0 * s2),
        "S_improved",
    );
}

#[test]
fn test_loops_that_leave_an_open_axis_are_errors() {
    let field: Field<U1, 2> =
        Field::identity(Arc::new(LatticeComplex::new([4, 5], [false, true])), 1.0);
    let message = "leaves the lattice";

    // The last plaquette starts one site before the boundary.
    assert!(field.try_plaquette(&[2, 4], 0, 1).is_ok());
    assert!(field.try_plaquette(&[2, 4], 1, 0).is_ok());
    assert_leaves_the_lattice(field.try_plaquette(&[3, 0], 0, 1), message);
    assert_leaves_the_lattice(field.try_plaquette(&[3, 0], 1, 0), message);
    assert_leaves_the_lattice(field.try_plaquette_action(&[3, 0], 0, 1), message);
    assert_leaves_the_lattice(field.try_field_strength(&[3, 0], 0, 1), message);

    // The second direction is the long side.
    assert!(field.try_rectangle(&[2, 4], 0, 1).is_ok());
    assert!(field.try_rectangle(&[1, 4], 1, 0).is_ok());
    assert_leaves_the_lattice(field.try_rectangle(&[2, 4], 1, 0), message);

    assert!(field.try_wilson_loop(&[0, 0], 0, 1, 3, 9).is_ok());
    assert!(field.try_wilson_loop(&[0, 0], 1, 0, 9, 3).is_ok());
    assert_leaves_the_lattice(field.try_wilson_loop(&[0, 0], 0, 1, 4, 1), message);
    assert_leaves_the_lattice(field.try_wilson_loop(&[0, 0], 1, 0, 1, 4), message);

    assert!(field.try_polyakov_loop(&[3, 4], 1).is_ok());
    assert_leaves_the_lattice(field.try_polyakov_loop(&[0, 0], 0), "periodic temporal");
}

#[test]
fn test_sites_outside_the_shape_are_errors() {
    let field: Field<U1, 2> = Field::identity(Arc::new(LatticeComplex::torus([4, 5])), 1.0);
    for site in [[4, 0], [0, 5], [9, 9]] {
        assert_leaves_the_lattice(field.try_plaquette(&site, 0, 1), "leaves the lattice");
        assert_leaves_the_lattice(field.try_rectangle(&site, 0, 1), "leaves the lattice");
        assert_leaves_the_lattice(
            field.try_wilson_loop(&site, 0, 1, 1, 1),
            "leaves the lattice",
        );
        assert_leaves_the_lattice(field.try_polyakov_loop(&site, 0), "not a site");
    }
}

#[test]
fn test_staple_of_a_cell_that_is_not_an_edge_is_an_error() {
    let field: Field<U1, 2> =
        Field::identity(Arc::new(LatticeComplex::new([4, 5], [false, true])), 1.0);
    for cell in [
        LatticeCell::vertex([1, 1]),
        LatticeCell::edge([3, 0], 0),
        LatticeCell::edge([0, 5], 1),
    ] {
        assert_leaves_the_lattice(field.try_staple(&cell), "not an edge");
        assert_leaves_the_lattice(
            field.try_local_action_change(&cell, &LinkVariable::identity()),
            "not an edge",
        );
    }
}

/// The charge sums the sites with a plaquette in all six planes.
#[test]
fn test_topological_charge_on_an_open_axis() {
    let shape = [3, 4, 5, 2];
    let (fa, fb) = (0.4_f64, 0.7_f64);
    let field: Field<U1, 4> = from_angles(LatticeComplex::open(shape), 1.0, |site, mu| match mu {
        1 => fa * site[0] as f64,
        3 => fb * site[2] as f64,
        _ => 0.0,
    });
    let sites = (2 * 3 * 4) as f64;
    let want = sites * fa.sin() * fb.sin() / (4.0 * PI * PI);
    assert_close(field.try_topological_charge().unwrap(), want, "Q");
}

/// The loop of `diag(e^{iθ}, e^{-iθ}, 1, ..)` links is the trace over `N`.
#[test]
fn test_polyakov_loop_divides_the_trace_by_n() {
    fn check<G: GaugeGroup>(re_trace_over_n: impl Fn(f64) -> f64) {
        let field: Field<G, 2> = from_angles(LatticeComplex::torus([3, 4]), 1.0, |_, mu| {
            if mu == 0 { 0.2 } else { 0.3 }
        });
        for (dir, holonomy) in [(0, 0.6), (1, 1.2)] {
            let want = re_trace_over_n(holonomy);
            assert_close(field.try_polyakov_loop(&[1, 2], dir).unwrap(), want, "P");
            assert_close(field.try_average_polyakov_loop(dir).unwrap(), want, "<P>");
        }
    }
    check::<SU2>(f64::cos);
    check::<SU3>(|x| (1.0 + 2.0 * x.cos()) / 3.0);
}
