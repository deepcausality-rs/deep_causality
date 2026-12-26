/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Tests of `DecNsSolver::body_force` and of the immersed no-slip it reads its friction from, against
//! closed forms (fluid at rest under gravity, Couette flow over a wall between the grid lines) and
//! against the drag of a square array of cylinders in Stokes flow.

use deep_causality_cfd::{BodyForceOneForm, CfdScalar, DecNsSolver, SolenoidalField};
use deep_causality_num::{BFloat16, Float106};
use deep_causality_physics::PhysicsErrorEnum;
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    ChainComplex, CubicalReggeGeometry, CutCellRegistry, HodgeDecomposeOptions, LatticeComplex,
    Manifold, Primitive,
};

type Lattice<const D: usize, R> = Manifold<LatticeComplex<D, R>, R>;

trait Scalar: CfdScalar + Into<f64> {}
impl<R: CfdScalar + Into<f64>> Scalar for R {}

fn lift<R: Scalar>(x: f64) -> R {
    R::from_f64(x).unwrap()
}

fn lattice_with<const D: usize, R: Scalar>(
    shape: [usize; D],
    periodic: [bool; D],
    dx: [f64; D],
    body: impl FnOnce(&LatticeComplex<D, R>, &CubicalReggeGeometry<D, R>) -> CutCellRegistry<D, R>,
) -> Lattice<D, R> {
    let lattice = LatticeComplex::<D, R>::new(shape, periodic);
    let metric = CubicalReggeGeometry::per_axis(dx.map(lift));
    let registry = body(&lattice, &metric);
    let total: usize = (0..=D).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![R::zero(); total], vec![total]).unwrap();
    Manifold::from_cubical_with_metric(lattice, data, metric.with_cut_cells(registry), 0)
}

fn lattice_around<const D: usize, R: Scalar>(
    shape: [usize; D],
    periodic: [bool; D],
    dx: [f64; D],
    body: Primitive<D, R>,
) -> Lattice<D, R> {
    lattice_with(shape, periodic, dx, |lattice, metric| {
        CutCellRegistry::from_primitive(lattice, metric, &body).unwrap()
    })
}

/// The edge integrals of the constant vector `g`.
fn uniform<const D: usize>(m: &Lattice<D, f64>, dx: [f64; D], g: [f64; D]) -> CausalTensor<f64> {
    let values: Vec<f64> = m
        .complex()
        .iter_cells(1)
        .map(|e| e.orientation().trailing_zeros() as usize)
        .map(|axis| g[axis] * dx[axis])
        .collect();
    let len = values.len();
    CausalTensor::new(values, vec![len]).unwrap()
}

fn at_rest<const D: usize, R: Scalar>(
    m: &Lattice<D, R>,
    solver: &DecNsSolver<'_, D, R>,
) -> SolenoidalField<R> {
    let len = D * m.complex().num_cells(0);
    let rest = CausalTensor::new(vec![R::zero(); len], vec![len]).unwrap();
    solver.seed_from_vertex_vectors(&rest).unwrap()
}

fn assert_close<const D: usize>(got: [f64; D], want: [f64; D], tol: f64, what: &str) {
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() < tol, "{what}: got {got:?}, want {want:?}");
    }
}

// ---------------------------------------------------------------------------
// Fluid at rest
// ---------------------------------------------------------------------------

/// In a closed box under gravity `g` the fluid stays at rest and `p = g·x + c`. The force on the body
/// is `−∮ p n dA` with that pressure at the centroid of each fragment, and there is no friction.
/// Along the axes in which the body is `closed`, the constant `c` is the one with a zero mean over
/// the surface.
fn assert_buoyancy<const D: usize>(
    shape: [usize; D],
    dx: [f64; D],
    body: Primitive<D, f64>,
    g: [f64; D],
    closed: [bool; D],
) {
    let m = lattice_around(shape, [false; D], dx, body);
    let force = BodyForceOneForm::new(uniform(&m, dx, g), &m).unwrap();
    let solver = DecNsSolver::new(&m, 0.1, 1e-3, Some(&force)).unwrap();
    let state = at_rest(&m, &solver);
    let (pressure, friction) = solver.body_force(&state).unwrap();

    // The constant c, read far from the body.
    let (bernoulli, _) = solver.pressure_diagnostic(&state).unwrap();
    let height = |x: [f64; D]| x.iter().zip(g).map(|(x, g)| x * g).sum::<f64>();
    let far = m.complex().shape().map(|n| n - 2);
    let c = m
        .complex()
        .iter_cells(0)
        .zip(bernoulli.as_tensor().as_slice())
        .find(|(v, _)| *v.position() == far)
        .map(|(_, b)| b - height(std::array::from_fn(|a| far[a] as f64 * dx[a])))
        .unwrap();
    let mut want = [0.0; D];
    let registry = m.metric().unwrap().cut_registry().unwrap();
    let fragments = || registry.iter().flat_map(|(_, cut)| cut.fragments());
    let area: f64 = fragments().map(|f| f.area()).sum();
    let mean = fragments()
        .map(|f| height(*f.centroid()) * f.area())
        .sum::<f64>()
        / area;
    for fragment in fragments() {
        for (axis, n) in fragment.outward_normal().iter().enumerate() {
            let constant = if closed[axis] { -mean } else { c };
            want[axis] -= (height(*fragment.centroid()) + constant) * n * fragment.area();
        }
    }
    assert!(want.iter().any(|w| w.abs() > 0.1), "{want:?}");
    assert_close(pressure, want, 1e-8, "pressure");
    assert_close(friction, [0.0; D], 1e-8, "friction");
}

#[test]
fn a_body_in_a_fluid_at_rest_feels_its_buoyancy_and_no_friction() {
    assert_buoyancy(
        [12, 11],
        [0.1, 0.13],
        Primitive::ball([0.55, 0.63], 0.31),
        [1.0, 2.0],
        [true, true],
    );
    // Reaches the lower wall.
    assert_buoyancy(
        [12, 11],
        [0.1, 0.13],
        Primitive::ball([0.55, 0.0], 0.31),
        [1.0, 2.0],
        [true, false],
    );
    // Stands between two no-slip walls.
    assert_buoyancy(
        [8, 5, 8],
        [0.1, 0.13, 0.11],
        Primitive::cylinder(1, [0.36, 0.0, 0.4], 0.24),
        [1.0, 2.0, -3.0],
        [true, false, true],
    );
}

/// A larger box shifts the constant of the pressure, which has a zero mean over the box. The body and
/// the pressure gradient stay the same, so the force does as well.
#[test]
fn the_pressure_force_does_not_depend_on_the_constant_of_the_pressure() {
    fn force<R: Scalar>(shape: [usize; 2], scale: f64) -> [f64; 2] {
        let dx = [0.1 * scale, 0.13 * scale];
        let disk = Primitive::ball([lift(0.55 * scale), lift(0.63 * scale)], lift(0.31 * scale));
        let m = lattice_around::<2, R>(shape, [false; 2], dx, disk);
        let gravity = m.complex().iter_cells(1).map(|e| match e.orientation() {
            1 => lift(dx[0]),
            _ => lift(2.0 * dx[1]),
        });
        let gravity: Vec<R> = gravity.collect();
        let len = gravity.len();
        let gravity = CausalTensor::new(gravity, vec![len]).unwrap();
        let gravity = BodyForceOneForm::new(gravity, &m).unwrap();
        let solver = DecNsSolver::new(&m, lift(0.1), lift(1e-3), Some(&gravity)).unwrap();
        let (pressure, _) = solver.body_force(&at_rest(&m, &solver)).unwrap();
        pressure.map(|p| p.into() / (scale * scale))
    }
    fn check<R: Scalar>(scale: f64, tol: f64) {
        let small = force::<R>([12, 11], scale);
        assert_close(force::<R>([16, 19], scale), small, tol, "pressure");
        // Buoyancy: the weight of the fluid the disk displaces.
        let area = std::f64::consts::PI * 0.31 * 0.31;
        assert_close(small, [-area, -2.0 * area], 0.01 * area + tol, "buoyancy");
    }
    check::<f32>(1.0, 1e-4);
    check::<f64>(1.0, 1e-9);
    check::<f64>(1e-3, 1e-9);
    check::<f64>(1e3, 1e-9);
    check::<Float106>(1.0, 1e-9);
}

/// A body across the seam of a periodic axis is closed, as the same body in the middle of the box is.
#[test]
fn the_force_does_not_depend_on_the_place_of_the_periodic_seam() {
    let force = |x: f64, y: f64| {
        let m = lattice_around([9, 8], [true; 2], [1.0; 2], Primitive::ball([x, y], 2.1));
        let g = BodyForceOneForm::new(uniform(&m, [1.0; 2], [0.01, 0.004]), &m).unwrap();
        let solver = DecNsSolver::new(&m, 0.1, 0.2, Some(&g)).unwrap();
        let mut state = at_rest(&m, &solver);
        for _ in 0..5 {
            state = solver.step(&state).unwrap().into_state();
        }
        solver.body_force(&state).unwrap()
    };
    let (pressure, friction) = force(4.3, 4.6);
    let (across_pressure, across_friction) = force(0.3, 0.6);
    assert_close(across_pressure, pressure, 1e-9, "pressure");
    assert_close(across_friction, friction, 1e-9, "friction");
}

/// A cylinder that repeats along its axis is the 2D body. Its force per unit length is the 2D one, for
/// even and odd numbers of cells, and it has no component along the axis.
#[test]
fn the_force_per_unit_length_of_an_extruded_cylinder_is_the_2d_force() {
    fn force<const D: usize>(m: &Lattice<D, f64>, dx: [f64; D]) -> [[f64; D]; 2] {
        let mut g = [0.0; D];
        g[0] = 0.01;
        let form = BodyForceOneForm::new(uniform(m, dx, g), m).unwrap();
        let solver = DecNsSolver::new(m, 0.1, 0.2, Some(&form)).unwrap();
        let mut state = at_rest(m, &solver);
        for _ in 0..10 {
            state = solver.step(&state).unwrap().into_state();
        }
        let (pressure, friction) = solver.body_force(&state).unwrap();
        [pressure, friction]
    }
    let (dx, center, radius) = ([1.0, 1.1], [4.3, 4.6], 2.1);
    let flat = lattice_around([9, 8], [true; 2], dx, Primitive::ball(center, radius));
    let want = force(&flat, dx);
    assert!(
        want.iter().all(|f| f[0] > 0.01 && f[1].abs() > 1e-5),
        "{want:?}"
    );
    for (cells, dz) in [(3, 1.0), (4, 1.0), (4, 0.7), (5, 1.3), (6, 1.0)] {
        let body = Primitive::cylinder(2, [center[0], center[1], 0.0], radius);
        let dx = [dx[0], dx[1], dz];
        let m = lattice_around([9, 8, cells], [true; 3], dx, body);
        for (got, want) in force(&m, dx).into_iter().zip(want) {
            let got = got.map(|f| f / (cells as f64 * dz));
            assert_close(got, [want[0], want[1], 0.0], 1e-9, "force per length");
        }
    }
}

/// A force `g` sets the fluid at rest in a periodic box in motion. Of the momentum it adds, the
/// pressure gradient takes a part, the fluid keeps a part, and the friction takes the rest.
#[test]
fn the_friction_closes_the_momentum_balance_of_a_starting_flow() {
    let (dx, g, dt) = ([0.1, 0.13], [1.0, 2.0], 1e-6);
    let disk = Primitive::ball([0.55, 0.63], 0.31);
    let m = lattice_around([12, 11], [true, true], dx, disk);
    let force = uniform(&m, dx, g);
    let mass = m.hodge_star_of(&vec![1.0; force.len()], 1);
    let form = BodyForceOneForm::new(force.clone(), &m).unwrap();
    let new = || DecNsSolver::new(&m, 0.1, dt, Some(&form)).unwrap();
    for solver in [new(), new().with_staircase_noslip()] {
        let state = at_rest(&m, &solver);
        let (_, friction) = solver.body_force(&state).unwrap();
        let (bernoulli, _) = solver.pressure_diagnostic(&state).unwrap();
        let gradient = m.exterior_derivative_of(bernoulli.as_tensor().as_slice(), 0);
        let moving = solver.step(&state).unwrap().into_state();
        let (mut want, mut kept) = ([0.0; 2], [0.0; 2]);
        for (e, cell) in m.complex().iter_cells(1).enumerate() {
            let axis = cell.orientation().trailing_zeros() as usize;
            let weight = mass.as_slice()[e] * dx[axis];
            let rate = moving.as_one_form().as_slice()[e] / dt;
            want[axis] += weight * (force.as_slice()[e] - gradient.as_slice()[e] - rate);
            kept[axis] += weight * rate;
        }
        assert!(
            want.iter().chain(&kept).all(|w| w.abs() > 0.01),
            "{want:?} {kept:?}"
        );
        assert_close(friction, want, 1e-4, "friction");
    }
}

// ---------------------------------------------------------------------------
// Couette flow over a wall between the grid lines
// ---------------------------------------------------------------------------

const NU: f64 = 0.1;

/// The state of `steps` steps from the profile `U·(y − y₀)/(1 − y₀)`, and the largest deviation from
/// it on a line in the fluid. The body fills `y < y₀`; the wall at `y = 1` moves with `U`. The
/// first line inside the body carries the extension of the profile.
fn couette<const D: usize, R: Scalar>(
    dx: [f64; D],
    y0: f64,
    wall: [f64; D],
) -> (f64, [f64; D], [f64; D]) {
    let rows = (1.0 / dx[1]).round() as usize + 1;
    let mut shape = [3; D];
    shape[1] = rows;
    let mut periodic = [true; D];
    periodic[1] = false;
    let mut normal = [R::zero(); D];
    normal[1] = R::one();
    let body = Primitive::halfspace(normal, lift(y0));
    let m = lattice_around::<D, R>(shape, periodic, dx, body);

    let h = dx.iter().fold(f64::INFINITY, |a, &b| a.min(b));
    let dt = 0.5 * h * h / (2.0 * D as f64 * NU);
    let solver = DecNsSolver::new(&m, lift(NU), lift(dt), None)
        .unwrap()
        .with_moving_wall(1, true, wall.map(lift))
        .unwrap();
    let profile = |row: usize| {
        let y = row as f64 * dx[1];
        if y + dx[1] > y0 {
            (y - y0) / (1.0 - y0)
        } else {
            0.0
        }
    };
    let edges: Vec<_> = m.complex().iter_cells(1).collect();
    let exact = |e: &deep_causality_topology::LatticeCell<D>| {
        let axis = e.orientation().trailing_zeros() as usize;
        wall[axis] * profile(e.position()[1])
    };
    let seed: Vec<R> = edges
        .iter()
        .map(|e| lift(exact(e) * dx[e.orientation().trailing_zeros() as usize]))
        .collect();
    let seed = CausalTensor::new(seed, vec![edges.len()]).unwrap();
    let mut state = solver.seed_from_edge_integrals(&seed).unwrap();
    for _ in 0..10 {
        state = solver.step(&state).unwrap().into_state();
    }
    let error = edges
        .iter()
        .zip(state.as_one_form().as_slice())
        .filter(|(e, _)| e.position()[1] as f64 * dx[1] > y0)
        .map(|(e, &u)| {
            let u: f64 = u.into();
            (u / dx[e.orientation().trailing_zeros() as usize] - exact(e)).abs()
        })
        .fold(0.0, f64::max);
    let (pressure, friction) = solver.body_force(&state).unwrap();
    // The exact friction per unit velocity: `ν/(1 − y₀)` on the wetted area.
    let area: f64 = (0..D).filter(|&a| a != 1).map(|a| 3.0 * dx[a]).product();
    let unit = NU * area / (1.0 - y0);
    (
        error,
        pressure.map(|p| p.into() / unit),
        friction.map(|f| f.into() / unit),
    )
}

/// The pressure on the wall is constant, so it has no component along the wall. Its normal component
/// is a constant of the gauge, because the wall does not close.
#[test]
fn couette_flow_over_a_wall_between_the_grid_lines_is_exact() {
    for cells in [8, 16] {
        for fraction in [0.1, 0.3, 0.5, 0.7, 0.9] {
            let h = 1.0 / cells as f64;
            let y0 = ((cells / 4) as f64 + fraction) * h;
            let (error, pressure, friction) = couette::<2, f64>([h, h], y0, [1.0, 0.0]);
            let what = format!("{cells} cells, fraction {fraction}");
            assert!(error < 1e-12, "{what}: profile error {error:e}");
            assert_close(friction, [1.0, 0.0], 1e-11, &what);
            assert!(pressure[0].abs() < 1e-11, "{what}: {pressure:?}");
        }
    }
}

#[test]
fn couette_friction_is_exact_in_3d_on_unequal_spacings() {
    let (error, pressure, friction) = couette::<3, f64>([0.21, 0.125, 0.3], 0.29, [1.0, 0.0, -0.5]);
    assert!(error < 1e-12, "profile error {error:e}");
    assert_close(friction, [1.0, 0.0, -0.5], 1e-11, "friction");
    assert_close([pressure[0], pressure[2]], [0.0; 2], 1e-11, "pressure");
}

#[test]
fn couette_friction_is_exact_in_every_precision() {
    fn check<R: Scalar>(tol: f64) {
        let (error, _, friction) = couette::<2, R>([0.125, 0.125], 0.29, [1.0, 0.0]);
        assert!(error < tol, "profile error {error:e}");
        assert_close(friction, [1.0, 0.0], tol, "friction");
    }
    check::<BFloat16>(0.0625);
    check::<f32>(1e-5);
    // The profile is computed in f64.
    check::<Float106>(1e-14);
}

// ---------------------------------------------------------------------------
// Stokes flow through a square array of cylinders
// ---------------------------------------------------------------------------

const PHI: f64 = 0.2;

/// Steady flow through a square array of cylinders of solid fraction `PHI` with `n` cells per period,
/// driven by the force `g` per unit volume: the superficial velocity, and the force on the cylinder.
fn array(n: usize, centre: [f64; 2], g: [f64; 2]) -> ([f64; 2], [f64; 2], [f64; 2]) {
    let h = 1.0 / n as f64;
    let disk = Primitive::ball(centre, (PHI / std::f64::consts::PI).sqrt());
    let m = lattice_with([n, n], [true, true], [h, h], |lattice, metric| {
        CutCellRegistry::from_primitive(lattice, metric, &disk)
            .unwrap()
            .with_cell_merging(0.25)
    });
    let force = BodyForceOneForm::new(uniform(&m, [h, h], g), &m).unwrap();
    let dt = 0.22 * h * h;
    let solver = DecNsSolver::new(&m, 1.0, dt, Some(&force))
        .unwrap()
        .with_warm_start()
        .with_cg_options(HodgeDecomposeOptions {
            tolerance: Some(1e-8),
            max_iterations: Some(5000),
        });
    let mut state = at_rest(&m, &solver);
    for _ in 0..(0.15 / dt) as usize {
        state = solver.step(&state).unwrap().into_state();
    }
    // The flux through the wetted duals, over the unit period.
    let flux = m.hodge_star_of(state.as_one_form().as_slice(), 1);
    let mut superficial = [0.0; 2];
    for (e, f) in m.complex().iter_cells(1).zip(flux.as_slice()) {
        superficial[e.orientation().trailing_zeros() as usize] += f * h;
    }
    let (pressure, friction) = solver.body_force(&state).unwrap();
    (superficial, pressure, friction)
}

#[test]
fn the_drag_of_a_cylinder_array_converges_to_the_reference() {
    // `F/(μU)` of a square array at φ = 0.2, with `F` the force `g·1²` on a whole period:
    // 51.5269 by the boundary integral method of L. Greengard, M. C. Kropinski, "Integral equation
    // methods for Stokes flow in doubly-periodic domains," Journal of Engineering Mathematics 48
    // (2004), 157-170, as tabulated by B. J. Leathers, "The Immersed Boundary Double Layer (IBDL)
    // Method," PhD thesis, University of California, Davis (2022), Table 6.2, arXiv:2210.07403.
    const REFERENCE: f64 = 51.5269;
    let g = 1e-3;
    let errors = [8, 12, 16].map(|n| {
        let (u, pressure, friction) = array(n, [0.5, 0.5], [g, 0.0]);
        // The steady flow hands the force on the fluid over to the cylinder.
        let total = (pressure[0] + friction[0]) / (g * (1.0 - PHI));
        assert!((total - 1.0).abs() < 0.02, "{n} cells: force {total}");
        g / u[0] / REFERENCE - 1.0
    });
    // 4, 6 and 8 cells per diameter.
    for (error, bound) in errors.iter().zip([0.25, 0.20, 0.12]) {
        assert!((0.0..bound).contains(error), "drag errors {errors:?}");
    }
    assert!(errors.is_sorted_by(|a, b| a > b), "drag errors {errors:?}");
}

/// Off the grid symmetry the grid itself turns the force on the cylinder, so both components count.
#[test]
fn the_force_follows_the_flow_direction() {
    let g = 1e-3;
    let (_, px, fx) = array(8, [0.53, 0.46], [g, 0.0]);
    let (_, py, fy) = array(8, [0.46, 0.53], [0.0, g]);
    let (_, pr, fr) = array(8, [0.53, 0.46], [-g, 0.0]);
    assert!(px[0] > 0.0 && fx[0] > 0.0, "{px:?} {fx:?}");
    assert!(px[1].abs() > 1e-3 * g && fx[1].abs() > 1e-3 * g);
    // Exchanging the axes exchanges the components.
    assert_close([py[1], py[0]], px, 1e-6 * g, "pressure across");
    assert_close([fy[1], fy[0]], fx, 1e-6 * g, "friction across");
    // In the Stokes limit the reversed flow exerts the reversed force.
    assert_close(pr.map(|p| -p), px, 1e-4 * g, "pressure reversed");
    assert_close(fr.map(|f| -f), fx, 1e-4 * g, "friction reversed");
}

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

#[test]
fn body_force_refuses_a_geometry_without_a_cut_face() {
    let plain = lattice_with::<2, f64>([6, 6], [true, true], [1.0, 1.0], |_, _| {
        CutCellRegistry::new()
    });
    // The wall lies on a grid line, so the body holds solid cells and no cut face.
    let aligned = lattice_around([6, 6], [true, false], [1.0, 1.0], {
        Primitive::halfspace([0.0, 1.0], 2.0)
    });
    let solid = aligned.metric().unwrap().cut_registry().unwrap();
    assert!(!solid.is_empty());
    for m in [&plain, &aligned] {
        let solver = DecNsSolver::new(m, 0.1, 0.1, None).unwrap();
        let error = solver.body_force(&at_rest(m, &solver)).unwrap_err();
        assert!(
            matches!(&error.0, PhysicsErrorEnum::PhysicalInvariantBroken(s) if s.contains("cut face")),
            "{error}"
        );
    }
}

fn boxed_disk(n: usize) -> Lattice<2, f64> {
    let disk = Primitive::ball([3.1, 3.2], 1.6);
    lattice_around([n, n], [false, false], [1.0, 1.0], disk)
}

#[test]
fn body_force_refuses_a_state_of_another_lattice() {
    let (m, other) = (boxed_disk(8), boxed_disk(9));
    let solver = DecNsSolver::new(&m, 0.1, 0.1, None).unwrap();
    let foreign = at_rest(&other, &DecNsSolver::new(&other, 0.1, 0.1, None).unwrap());
    let error = solver.body_force(&foreign).unwrap_err();
    assert!(
        matches!(error.0, PhysicsErrorEnum::DimensionMismatch(_)),
        "{error}"
    );
}

#[test]
fn body_force_reports_a_projection_that_does_not_converge() {
    let m = boxed_disk(8);
    let force = BodyForceOneForm::new(uniform(&m, [1.0, 1.0], [1.0, 2.0]), &m).unwrap();
    let solver = DecNsSolver::new(&m, 0.1, 0.1, Some(&force)).unwrap();
    let state = at_rest(&m, &solver);
    let starved = solver.with_cg_options(HodgeDecomposeOptions {
        tolerance: Some(1e-12),
        max_iterations: Some(1),
    });
    let error = starved.body_force(&state).unwrap_err();
    assert!(
        matches!(error.0, PhysicsErrorEnum::TopologyError(_)),
        "{error}"
    );
}

#[test]
fn body_force_refuses_a_graded_geometry() {
    let lattice = LatticeComplex::<2, f64>::new([8, 8], [false, false]);
    let lengths = vec![1.0; lattice.num_cells(1)];
    let metric = CubicalReggeGeometry::from_edge_lengths(lengths);
    let disk = Primitive::ball([3.1, 3.2], 1.6);
    let registry = CutCellRegistry::from_primitive(&lattice, &metric, &disk).unwrap();
    let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    let m = Manifold::from_cubical_with_metric(lattice, data, metric.with_cut_cells(registry), 0);
    let solver = DecNsSolver::new(&m, 0.1, 0.1, None).unwrap();
    let error = solver.body_force(&at_rest(&m, &solver)).unwrap_err();
    assert!(
        matches!(error.0, PhysicsErrorEnum::TopologyError(_)),
        "{error}"
    );
    // A state of another lattice is the first thing to report.
    let other = boxed_disk(9);
    let foreign = at_rest(&other, &DecNsSolver::new(&other, 0.1, 0.1, None).unwrap());
    let error = solver.body_force(&foreign).unwrap_err();
    assert!(
        matches!(error.0, PhysicsErrorEnum::DimensionMismatch(_)),
        "{error}"
    );
}
