/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Group F — the surface-force diagnostic (`add-slip-boundaries-and-surface-forces`).
//!
//! Pinned analytically (2D disk + 3D cylinder): the fragment normals close (`∮ n dA = 0`); a
//! uniform pressure yields zero net force; a linear pressure gradient yields `−∇p · V_solid`
//! (the buoyancy-like force); and the coefficient helper normalizes correctly. The viscous
//! (friction) traction is pinned against a linear shear over a flat plate (analytic wall shear)
//! and exercised at the full cylinder drag in the D2/D3 example.

use deep_causality_cfd::{
    dec_sample_velocity, force_coefficient, fragment_area_vector, pressure_surface_force,
    viscous_surface_force, wall_heat_flux,
};
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    ChainComplex, CubicalReggeGeometry, CutCell, CutCellRegistry, CutFaceFragment, LatticeComplex,
    Manifold, Primitive, SourceGeometry,
};

/// Discrete solid volume in the registry (solid cells full; cut cells their dry part).
fn solid_volume_2d(registry: &CutCellRegistry<2, f64>, full: f64) -> f64 {
    registry
        .iter()
        .map(|(_, c)| {
            if c.class().is_solid() {
                full
            } else {
                c.full_volume() - c.fluid_volume()
            }
        })
        .sum()
}

#[test]
fn pressure_force_on_a_disk_is_consistent_2d() {
    let n = 24;
    let h = 1.0 / (n - 1) as f64;
    let lattice = LatticeComplex::<2, f64>::new([n, n], [false, false]);
    let metric = CubicalReggeGeometry::<2, f64>::uniform(h);
    let disk = Primitive::<2, f64>::ball([0.5, 0.5], 0.2);
    let registry = CutCellRegistry::from_primitive(&lattice, &metric, &disk).unwrap();

    // The fragment normals of a closed body sum to (approximately) zero.
    let area_vec = fragment_area_vector(&registry);
    assert!(
        area_vec[0].abs() < 1e-9 && area_vec[1].abs() < 1e-9,
        "fragment normals do not close: {area_vec:?}"
    );

    // A uniform pressure exerts zero net force (closed surface).
    let uniform = pressure_surface_force(&registry, |_| 3.0);
    assert!(
        uniform[0].abs() < 1e-9 && uniform[1].abs() < 1e-9,
        "uniform pressure gave a net force: {uniform:?}"
    );

    // A linear pressure gradient p = g·x exerts F = −g·V_solid (buoyancy-like).
    let cell_centers: Vec<[f64; 2]> = lattice
        .iter_cells(2)
        .map(|c| {
            let p = c.position();
            [(p[0] as f64 + 0.5) * h, (p[1] as f64 + 0.5) * h]
        })
        .collect();
    let g = [2.0_f64, 0.0];
    let force = pressure_surface_force(&registry, |id| {
        g[0] * cell_centers[id][0] + g[1] * cell_centers[id][1]
    });
    let v_solid = solid_volume_2d(&registry, h * h);
    let expected = -g[0] * v_solid;
    // Cell-center pressure evaluation ⇒ an O(h) approximation to the exact surface integral.
    assert!(
        (force[0] - expected).abs() < 0.1 * expected.abs().max(1e-6),
        "linear-gradient drag {} far from analytic {expected}",
        force[0]
    );
    assert!(
        force[1].abs() < 0.05 * expected.abs(),
        "spurious lift {}",
        force[1]
    );
}

#[test]
fn pressure_force_on_a_cylinder_is_consistent_3d() {
    let n = 14;
    let h = 1.0 / (n - 1) as f64;
    // periodic along the cylinder axis (z) ⇒ no caps ⇒ the curved surface is closed.
    let lattice = LatticeComplex::<3, f64>::new([n, n, n], [false, false, true]);
    let metric = CubicalReggeGeometry::<3, f64>::uniform(h);
    let cyl = Primitive::<3, f64>::cylinder(2, [0.5, 0.5, 0.5], 0.2);
    let registry = CutCellRegistry::from_primitive(&lattice, &metric, &cyl).unwrap();

    let area_vec = fragment_area_vector(&registry);
    assert!(
        area_vec.iter().all(|a| a.abs() < 1e-9),
        "3D cylinder fragment normals do not close: {area_vec:?}"
    );

    let uniform = pressure_surface_force(&registry, |_| 2.0);
    assert!(
        uniform.iter().all(|f| f.abs() < 1e-9),
        "3D uniform pressure gave a net force: {uniform:?}"
    );
}

/// Two walls of an open patch, `(0.6, 0.8)·0.5` and `(0, -1)·0.25`, add up to `(0.3, 0.15)`.
#[test]
fn the_area_vector_of_an_open_patch_is_the_sum_of_its_walls() {
    let wall = |area, normal| CutFaceFragment::new(area, normal, [0.5, 0.5], SourceGeometry::Plane);
    let mut registry = CutCellRegistry::<2, f64>::new();
    registry.insert(
        0,
        CutCell::cut(1.0, 0.5, [[0.5; 2]; 2], vec![wall(0.5, [0.6, 0.8])]),
    );
    registry.insert(
        1,
        CutCell::cut(1.0, 0.5, [[0.5; 2]; 2], vec![wall(0.25, [0.0, -1.0])]),
    );
    let area = fragment_area_vector(&registry);
    assert!((area[0] - 0.3).abs() < 1e-15, "{area:?}");
    assert!((area[1] - 0.15).abs() < 1e-15, "{area:?}");
}

/// A no-slip linear shear `u = (a·(y − y_wall), 0)` over a flat plate (half-space solid `y ≤ y_wall`,
/// outward normal `(0, 1)`, the plate at rest so `u = 0` at the wall) has the exact wall traction
/// `τ·n = (μ·a, 0)` per unit area, so the net viscous force is `F = (μ·a·A, 0)` with `A` the total
/// cut-face area. The one-sided wall-normal gradient anchored at the fragment centroid (on the wall,
/// where `u = 0`) recovers `∂u_x/∂n = a` exactly on this linear field — independent of the sample
/// distance `Δh` — so the force matches the analytic traction to rounding. (`A` is read from the
/// fragments rather than assumed; fragment-area exactness is gated in the cut-cell tests.)
#[test]
fn viscous_force_on_a_linear_shear_matches_analytic_2d() {
    let n = 20;
    let h = 0.05; // domain 1.0 × 1.0
    let a = 2.0; // shear rate dU/dy
    let mu = 0.1; // dynamic viscosity (ρ = 1 ⇒ μ = ν)
    let y_wall = 0.525; // plate plane (matches the half-space offset)

    let lattice = LatticeComplex::<2, f64>::new([n, n], [false, false]);
    let base = CubicalReggeGeometry::<2, f64>::uniform(h);
    // Solid below, fluid above; the cut row sits mid-cell so the cells are genuinely partial.
    let plate = Primitive::<2, f64>::halfspace([0.0, 1.0], y_wall);
    let registry = CutCellRegistry::from_primitive(&lattice, &base, &plate).unwrap();

    let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    let manifold = Manifold::from_cubical_with_metric(lattice, data, base, 0);

    // Seed the no-slip linear shear at the vertices (zero at the wall plane y_wall).
    let n0 = manifold.complex().num_cells(0);
    let mut vv = vec![0.0; 2 * n0];
    for (i, v) in manifold.complex().iter_cells(0).enumerate() {
        let y = v.position()[1] as f64 * h;
        vv[2 * i] = a * (y - y_wall); // u_x, zero at the wall
        vv[2 * i + 1] = 0.0; // u_y
    }
    let vertex_vectors = CausalTensor::new(vv, vec![2 * n0]).unwrap();
    let edge_form = manifold.de_rham(&vertex_vectors).unwrap();

    // Total cut-face area (every fragment normal is +y for a horizontal plate).
    let total_area: f64 = registry
        .iter()
        .flat_map(|(_, c)| c.fragments())
        .map(|f| f.area())
        .sum();

    let force = viscous_surface_force(&manifold, &registry, &edge_form, mu).unwrap();
    let expected_fx = mu * a * total_area;
    assert!(
        (force[0] - expected_fx).abs() < 1e-9,
        "viscous drag {} far from analytic {expected_fx}",
        force[0]
    );
    assert!(force[1].abs() < 1e-9, "spurious viscous lift {}", force[1]);
}

/// A quiescent field exerts no viscous force (zero gradient over every fragment).
#[test]
fn viscous_force_is_zero_for_a_quiescent_field_2d() {
    let n = 16;
    let h = 1.0 / (n - 1) as f64;
    let lattice = LatticeComplex::<2, f64>::new([n, n], [false, false]);
    let base = CubicalReggeGeometry::<2, f64>::uniform(h);
    let disk = Primitive::<2, f64>::ball([0.5, 0.5], 0.2);
    let registry = CutCellRegistry::from_primitive(&lattice, &base, &disk).unwrap();

    let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    let manifold = Manifold::from_cubical_with_metric(lattice, data, base, 0);

    let n1 = manifold.complex().num_cells(1);
    let edge_form = CausalTensor::new(vec![0.0; n1], vec![n1]).unwrap();
    let force = viscous_surface_force(&manifold, &registry, &edge_form, 0.1).unwrap();
    assert!(
        force.iter().all(|f| f.abs() < 1e-12),
        "quiescent field gave a viscous force: {force:?}"
    );
}

/// A per-edge (graded) geometry has no single per-axis spacing for the difference stencil, so the
/// viscous diagnostic rejects it rather than silently using a wrong `dx`.
#[test]
fn viscous_force_rejects_per_edge_geometry_2d() {
    let n = 8;
    let h = 1.0 / (n - 1) as f64;
    let lattice = LatticeComplex::<2, f64>::new([n, n], [false, false]);
    let uniform = CubicalReggeGeometry::<2, f64>::uniform(h);
    let disk = Primitive::<2, f64>::ball([0.5, 0.5], 0.2);
    let registry = CutCellRegistry::from_primitive(&lattice, &uniform, &disk).unwrap();

    // A per-edge geometry with all lengths equal is still represented as `PerEdge`, so
    // `axis_lengths()` returns `None`.
    let n1 = lattice.num_cells(1);
    let per_edge = CubicalReggeGeometry::<2, f64>::from_edge_lengths(vec![h; n1]);
    let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    let manifold = Manifold::from_cubical_with_metric(lattice, data, per_edge, 0);

    let edge_form = CausalTensor::new(vec![0.0; n1], vec![n1]).unwrap();
    assert!(viscous_surface_force(&manifold, &registry, &edge_form, 0.1).is_err());
}

#[test]
fn force_coefficient_normalizes_correctly() {
    // C = F / (½ρU²A), ρ = 1.
    let c = force_coefficient(2.7_f64, 3.0, 0.2);
    let expected = 2.7 / (0.5 * 9.0 * 0.2);
    assert!((c - expected).abs() < 1e-12);
}

// --- Fourier-law wall heat flux over cut-cell fragments -------------------------------------------
// (`add-dec-scalar-transport-wall-heat-flux`). The thermal counterpart of the viscous traction
// above: same fragments, same one-sided wall-normal reconstruction, temperature in place of
// velocity. The reference is **exact**, not tolerated — under a linear profile the reconstruction
// reproduces ∂T/∂n with no truncation error, so q = −k·G·A holds to machine precision, and holds at
// every spacing. That pins the sign convention, the area weighting, the wall-normal step and the
// multilinear sample at once: if any one is wrong the number moves by a factor, not a rounding.

const N: usize = 8;
/// Deliberately **not** 1.0. With unit spacing the wall-normal step `Δh` equals 1 and dividing by it
/// is a no-op, so a test built on `H = 1` cannot see whether `Δh` is applied at all — an injection
/// that deletes the division passes unnoticed. A non-unit spacing makes the factor observable.
const H: f64 = 0.25;

/// A manifold carrying one cut cell at `base` with a single planar fragment of `area`, whose
/// outward normal is `+x` and whose centroid sits on that cell's `+x` face at mid height.
fn plate_manifold(
    area: f64,
) -> (
    Manifold<LatticeComplex<2, f64>, f64>,
    CutCellRegistry<2, f64>,
) {
    let lattice = LatticeComplex::<2, f64>::new([N, N], [false, false]);
    let cells: Vec<_> = lattice.iter_cells(2).collect();
    let base = [3usize, 3usize];
    let cell_id = cells
        .iter()
        .position(|c| *c.position() == base)
        .expect("the base cell exists");

    let fragment = CutFaceFragment::<2, f64>::new(
        area,
        [1.0, 0.0], // outward normal: +x
        // Physical lattice coordinates (`index · H`), not index units. Cell [3,3] spans
        // x ∈ [3H, 4H], so its +x face is at x = 4H with the fragment centroid at mid height 3.5H.
        [4.0 * H, 3.5 * H],
        SourceGeometry::Plane,
    );
    let mut registry = CutCellRegistry::<2, f64>::new();
    registry.insert(
        cell_id,
        CutCell::<2, f64>::cut(1.0, 0.5, [[1.0, 1.0], [1.0, 1.0]], vec![fragment]),
    );

    let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    let metric = CubicalReggeGeometry::<2, f64>::uniform(H);
    let manifold = Manifold::from_cubical_with_metric(lattice, data, metric, 0);
    (manifold, registry)
}

/// The 0-cochain `T(x, y) = t_wall + gradient·(x − x_wall)` — linear in the wall-normal direction.
fn linear_field(
    m: &Manifold<LatticeComplex<2, f64>, f64>,
    t_wall: f64,
    gradient: f64,
    x_wall: f64,
) -> CausalTensor<f64> {
    let vals: Vec<f64> = m
        .complex()
        .iter_cells(0)
        .map(|v| {
            let p = v.position();
            t_wall + gradient * (p[0] as f64 * H - x_wall)
        })
        .collect();
    let n = vals.len();
    CausalTensor::new(vals, vec![n]).unwrap()
}

#[test]
fn a_linear_profile_reproduces_fouriers_law_exactly() {
    // ∂T/∂n = G by construction, so q = −k·G·A with no discretisation error to absorb.
    let (m, reg) = plate_manifold(1.0);
    let (t_wall, gradient, k) = (10.0, 2.0, 3.0);
    let t = linear_field(&m, t_wall, gradient, 4.0 * H);

    let q = wall_heat_flux(&m, &reg, &t, t_wall, k).unwrap();
    let expected = -k * gradient * 1.0;
    assert!(
        (q - expected).abs() < 1e-12,
        "Fourier flux: got {q}, analytic −k·G·A = {expected}"
    );
}

#[test]
fn the_flux_scales_linearly_with_area_conductivity_and_gradient() {
    // Each factor enters once. A squared or dropped factor shows up here as a ratio far from 1.
    let (t_wall, x_wall) = (10.0, 4.0 * H);
    let base = {
        let (m, reg) = plate_manifold(1.0);
        let t = linear_field(&m, t_wall, 2.0, x_wall);
        wall_heat_flux(&m, &reg, &t, t_wall, 3.0).unwrap()
    };

    let double_area = {
        let (m, reg) = plate_manifold(2.0);
        let t = linear_field(&m, t_wall, 2.0, x_wall);
        wall_heat_flux(&m, &reg, &t, t_wall, 3.0).unwrap()
    };
    let double_k = {
        let (m, reg) = plate_manifold(1.0);
        let t = linear_field(&m, t_wall, 2.0, x_wall);
        wall_heat_flux(&m, &reg, &t, t_wall, 6.0).unwrap()
    };
    let double_grad = {
        let (m, reg) = plate_manifold(1.0);
        let t = linear_field(&m, t_wall, 4.0, x_wall);
        wall_heat_flux(&m, &reg, &t, t_wall, 3.0).unwrap()
    };

    for (name, v) in [
        ("area", double_area),
        ("conductivity", double_k),
        ("gradient", double_grad),
    ] {
        assert!(
            (v / base - 2.0).abs() < 1e-12,
            "doubling {name} must double the flux: ratio {}",
            v / base
        );
    }
}

#[test]
fn an_isothermal_field_carries_no_flux() {
    let (m, reg) = plate_manifold(1.0);
    let t_wall = 7.5;
    let t = linear_field(&m, t_wall, 0.0, 4.0 * H);
    let q = wall_heat_flux(&m, &reg, &t, t_wall, 3.0).unwrap();
    assert!(
        q.abs() < 1e-14,
        "an isothermal field must carry no flux, got {q}"
    );
}

#[test]
fn the_flux_reverses_with_the_temperature_difference() {
    // The sign convention: with n the body's outward normal, positive q is heat leaving the wall.
    // A fluid colder than the wall (negative gradient outward) must give q > 0.
    let (m, reg) = plate_manifold(1.0);
    let (t_wall, k) = (10.0, 3.0);

    let hot_fluid =
        wall_heat_flux(&m, &reg, &linear_field(&m, t_wall, 2.0, 4.0 * H), t_wall, k).unwrap();
    let cold_fluid = wall_heat_flux(
        &m,
        &reg,
        &linear_field(&m, t_wall, -2.0, 4.0 * H),
        t_wall,
        k,
    )
    .unwrap();

    assert!(
        cold_fluid > 0.0,
        "a fluid colder than the wall must draw heat out of it (q > 0), got {cold_fluid}"
    );
    assert!(
        hot_fluid < 0.0,
        "a fluid hotter than the wall must drive heat into it (q < 0), got {hot_fluid}"
    );
    assert!(
        (hot_fluid + cold_fluid).abs() < 1e-12,
        "reversing ΔT must reverse the sign and preserve the magnitude: {hot_fluid} vs {cold_fluid}"
    );
}

#[test]
fn the_flux_refuses_malformed_inputs() {
    let (m, reg) = plate_manifold(1.0);
    let t = linear_field(&m, 10.0, 2.0, 4.0 * H);

    assert!(
        wall_heat_flux(&m, &reg, &t, 10.0, f64::NAN).is_err(),
        "a non-finite conductivity must be refused"
    );
    assert!(wall_heat_flux(&m, &reg, &t, f64::INFINITY, 3.0).is_err());

    let wrong = CausalTensor::new(vec![0.0; 3], vec![3]).unwrap();
    assert!(
        wall_heat_flux(&m, &reg, &wrong, 10.0, 3.0).is_err(),
        "a scalar that is not one value per vertex must be refused"
    );
}

#[test]
fn an_empty_registry_carries_no_flux() {
    let (m, _reg) = plate_manifold(1.0);
    let empty = CutCellRegistry::<2, f64>::new();
    let t = linear_field(&m, 10.0, 2.0, 4.0 * H);
    let q = wall_heat_flux(&m, &empty, &t, 10.0, 3.0).unwrap();
    assert_eq!(q, 0.0, "no body means no wetted surface and no flux");
}

/// The viscous force, the pressure force and the heat flux of a disk on a torus do not depend on
/// where the disk sits, the seam included, when the fields move with it.
#[test]
fn surface_integrals_of_a_body_across_the_periodic_seam_match_the_shifted_body() {
    let n = 12;
    let h = 0.25;
    let period = n as f64 * h;
    let forces = |shift: [usize; 2]| {
        let lattice = LatticeComplex::<2, f64>::square_torus(n);
        let metric = CubicalReggeGeometry::<2, f64>::uniform(h);
        let center = [0, 1].map(|a: usize| ([1.4, 1.55][a] + shift[a] as f64 * h) % period);
        let disk = Primitive::<2, f64>::ball(center, 0.6);
        let registry = CutCellRegistry::from_primitive(&lattice, &metric, &disk)
            .unwrap()
            .with_deterministic_order();

        let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();
        let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
        let m = Manifold::from_cubical_with_metric(lattice, data, metric, 0);

        // Fields without any symmetry, moved with the body.
        let at = |p: &[usize; 2], salt: usize| {
            let q = [0, 1].map(|a: usize| (p[a] + n - shift[a]) % n);
            ((q[0] * 7 + q[1] * 5 + q[0] * q[1] * 3 + salt) % 11) as f64
        };
        let edges = m.complex().iter_cells(1);
        let u: Vec<f64> = edges
            .map(|e| at(e.position(), e.orientation() as usize))
            .collect();
        let u = CausalTensor::new(u.clone(), vec![u.len()]).unwrap();
        let t: Vec<f64> = m
            .complex()
            .iter_cells(0)
            .map(|v| at(v.position(), 4))
            .collect();
        let t = CausalTensor::new(t.clone(), vec![t.len()]).unwrap();
        let cells: Vec<f64> = m
            .complex()
            .iter_cells(2)
            .map(|c| at(c.position(), 6))
            .collect();

        let [vx, vy] = viscous_surface_force(&m, &registry, &u, 0.1).unwrap();
        let [px, py] = pressure_surface_force(&registry, |id| cells[id]);
        [
            vx,
            vy,
            px,
            py,
            wall_heat_flux(&m, &registry, &t, 1.5, 0.7).unwrap(),
        ]
    };
    let home = forces([0, 0]);
    assert!(home.iter().all(|f| f.abs() > 1e-3), "{home:?}");
    for shift in [[6, 0], [0, 6], [7, 6], [5, 5], [8, 3]] {
        for (got, want) in forces(shift).iter().zip(&home) {
            assert!(
                (got - want).abs() < 1e-11,
                "{shift:?}: {got} against {want}"
            );
        }
    }
}

/// A disk enclosed by one cell has four walls, so a uniform stream drags it.
#[test]
fn a_body_inside_one_cell_carries_a_viscous_force() {
    let lattice = LatticeComplex::<2, f64>::square_torus(6);
    let metric = CubicalReggeGeometry::<2, f64>::uniform(1.0);
    let (r, mu) = (0.3, 0.1);
    let disk = Primitive::<2, f64>::ball([2.5, 2.5], r);
    let registry = CutCellRegistry::from_primitive(&lattice, &metric, &disk).unwrap();
    let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    let m = Manifold::from_cubical_with_metric(lattice, data, metric, 0);
    let u: Vec<f64> = m
        .complex()
        .iter_cells(1)
        .map(|e| if e.orientation() == 1 { 1.0 } else { 0.0 })
        .collect();
    let u = CausalTensor::new(u.clone(), vec![u.len()]).unwrap();
    // Two walls along the stream carry `mu·u` each, the two across it twice that.
    let force = viscous_surface_force(&m, &registry, &u, mu).unwrap();
    let quarter = 0.5 * std::f64::consts::PI * r;
    assert!((force[0] - 6.0 * mu * quarter).abs() < 1e-13, "{force:?}");
    assert!(force[1].abs() < 1e-13, "{force:?}");
}

/// A lattice with a periodic axis of no cells holds no body: a registry entry for it is skipped.
#[test]
fn a_lattice_without_cells_carries_no_force() {
    let wall = CutFaceFragment::new(1.0, [1.0, 0.0], [0.5, 0.5], SourceGeometry::Plane);
    let mut registry = CutCellRegistry::<2, f64>::new();
    registry.insert(0, CutCell::cut(1.0, 0.5, [[0.5; 2]; 2], vec![wall]));
    for shape in [[0, 4], [4, 0], [0, 0]] {
        let lattice = LatticeComplex::<2, f64>::new(shape, [true, true]);
        let metric = CubicalReggeGeometry::<2, f64>::uniform(1.0);
        let empty = || CausalTensor::new(Vec::new(), vec![0]).unwrap();
        let m = Manifold::from_cubical_with_metric(lattice, empty(), metric, 0);
        let force = viscous_surface_force(&m, &registry, &empty(), 0.1).unwrap();
        assert_eq!(force, [0.0; 2], "{shape:?}");
        let flux = wall_heat_flux(&m, &registry, &empty(), 1.0, 1.0).unwrap();
        assert_eq!(flux, 0.0, "{shape:?}");
    }
}

/// One planar wall fragment of `area` in a 3D box with unequal spacings, facing `side` along `axis`,
/// at the middle of the cell it sits in.
fn wall_in_a_box(
    axis: usize,
    side: f64,
    area: f64,
    wall: [f64; 3],
) -> (
    Manifold<LatticeComplex<3, f64>, f64>,
    CutCellRegistry<3, f64>,
) {
    let lattice = LatticeComplex::<3, f64>::new([6, 7, 8], [false; 3]);
    let mut normal = [0.0; 3];
    // Not unit length: the traction uses the direction only.
    normal[axis] = side * 2.0;
    let fragment = CutFaceFragment::new(area, normal, wall, SourceGeometry::Plane);
    let mut registry = CutCellRegistry::new();
    registry.insert(0, CutCell::cut(1.0, 0.5, [[1.0; 2]; 3], vec![fragment]));
    let total: usize = (0..=3).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    let metric = CubicalReggeGeometry::per_axis(BOX_DX);
    (
        Manifold::from_cubical_with_metric(lattice, data, metric, 0),
        registry,
    )
}

const BOX_DX: [f64; 3] = [0.5, 0.4, 0.25];

/// `u = d·g` with `d` the distance from a wall along each axis and side in turn, and `g` with a
/// wall-normal part: the traction is `μ(g + n(g·n))`.
#[test]
fn the_wall_traction_holds_for_every_wall_direction_in_3d() {
    let (mu, area, g) = (0.3, 0.7, [1.0, -2.0, 0.5]);
    // Off the vertices, in the middle of the box.
    let wall = [1.25, 1.2, 0.875];
    for axis in 0..3 {
        for side in [1.0, -1.0] {
            let (m, registry) = wall_in_a_box(axis, side, area, wall);
            // The field vanishes on the wall's far side, as inside a body.
            let vertex: Vec<f64> = m
                .complex()
                .iter_cells(0)
                .flat_map(|v| {
                    let d = side * (v.position()[axis] as f64 * BOX_DX[axis] - wall[axis]);
                    g.map(|c| c * d)
                })
                .collect();
            let len = vertex.len();
            let u = m
                .de_rham(&CausalTensor::new(vertex, vec![len]).unwrap())
                .unwrap();
            let force = viscous_surface_force(&m, &registry, &u, mu).unwrap();
            for c in 0..3 {
                let normal_part = if c == axis { g[axis] } else { 0.0 };
                let expected = mu * area * (g[c] + normal_part);
                assert!(
                    (force[c] - expected).abs() < 1e-12,
                    "axis {axis}, side {side}, component {c}: {} expected {expected}",
                    force[c]
                );
            }
        }
    }
}

/// A linear temperature gives `q = −k·A·∂T/∂n` for every wall direction in 3D.
#[test]
fn fouriers_law_holds_for_every_wall_direction_in_3d() {
    let (k, area, t_wall, gradient) = (0.6, 0.7, 5.0, [2.0, -3.0, 4.0]);
    let wall = [1.25, 1.2, 0.875];
    for axis in 0..3 {
        for side in [1.0, -1.0] {
            let (m, registry) = wall_in_a_box(axis, side, area, wall);
            let t: Vec<f64> = m
                .complex()
                .iter_cells(0)
                .map(|v| {
                    t_wall
                        + (0..3)
                            .map(|a| gradient[a] * (v.position()[a] as f64 * BOX_DX[a] - wall[a]))
                            .sum::<f64>()
                })
                .collect();
            let len = t.len();
            let t = CausalTensor::new(t, vec![len]).unwrap();
            let q = wall_heat_flux(&m, &registry, &t, t_wall, k).unwrap();
            let expected = -k * area * side * gradient[axis];
            assert!(
                (q - expected).abs() < 1e-12,
                "axis {axis}, side {side}: {q}, expected {expected}"
            );
        }
    }
}

/// A wall whose sample falls beyond the low edge of an open box reads the same as its mirror image
/// beyond the high edge.
#[test]
fn a_wall_at_the_low_edge_mirrors_a_wall_at_the_high_edge() {
    for (axis, extent) in [(0, 2.5), (1, 2.4), (2, 1.75)] {
        let loads = |side: f64| {
            let offset = 0.3 * BOX_DX[axis];
            let mut wall = [1.25, 1.2, 0.875];
            wall[axis] = if side < 0.0 { offset } else { extent - offset };
            let (m, registry) = wall_in_a_box(axis, side, 1.0, wall);
            let n1 = m.complex().num_cells(1);
            let transverse = 1u32 << ((axis + 1) % 3);
            let u: Vec<f64> = m
                .complex()
                .iter_cells(1)
                .map(|c| {
                    if c.orientation() == transverse {
                        1.0
                    } else {
                        0.0
                    }
                })
                .collect();
            let u = CausalTensor::new(u, vec![n1]).unwrap();
            let n0 = m.complex().num_cells(0);
            let t = CausalTensor::new(vec![3.0; n0], vec![n0]).unwrap();
            (
                viscous_surface_force(&m, &registry, &u, 0.1).unwrap()[(axis + 1) % 3],
                wall_heat_flux(&m, &registry, &t, 1.0, 0.5).unwrap(),
            )
        };
        let (low, high) = (loads(-1.0), loads(1.0));
        assert!(
            (low.0 - high.0).abs() < 1e-12,
            "axis {axis}: force {low:?} {high:?}"
        );
        assert!(
            (low.1 - high.1).abs() < 1e-12,
            "axis {axis}: flux {low:?} {high:?}"
        );
        assert!(high.0 > 0.0 && high.1 < 0.0, "axis {axis}: {high:?}");
    }
}

/// A transport coefficient must be finite and non-negative, and a fragment must have a finite place.
#[test]
fn surface_integrals_refuse_malformed_coefficients_and_walls() {
    let (m, registry) = wall_in_a_box(0, 1.0, 1.0, [1.25, 1.2, 0.875]);
    let u = CausalTensor::new(
        vec![0.1; m.complex().num_cells(1)],
        vec![m.complex().num_cells(1)],
    )
    .unwrap();
    let t = CausalTensor::new(
        vec![3.0; m.complex().num_cells(0)],
        vec![m.complex().num_cells(0)],
    )
    .unwrap();
    for bad in [f64::NAN, f64::INFINITY, -0.1] {
        assert!(
            viscous_surface_force(&m, &registry, &u, bad).is_err(),
            "{bad}"
        );
        assert!(
            wall_heat_flux(&m, &registry, &t, 1.0, bad).is_err(),
            "{bad}"
        );
    }
    assert_eq!(
        viscous_surface_force(&m, &registry, &u, 0.0).unwrap(),
        [0.0; 3]
    );
    assert_eq!(wall_heat_flux(&m, &registry, &t, 1.0, 0.0).unwrap(), 0.0);

    let (m, lost) = wall_in_a_box(0, 1.0, 1.0, [f64::NAN, 1.2, 0.875]);
    assert!(viscous_surface_force(&m, &lost, &u, 0.1).is_err());
    assert!(wall_heat_flux(&m, &lost, &t, 1.0, 0.1).is_err());
}

#[test]
fn a_geometry_with_a_non_positive_spacing_is_refused() {
    let (m, registry) = plate_manifold(1.0);
    let n0 = m.complex().num_cells(0);
    let n1 = m.complex().num_cells(1);
    let t = CausalTensor::new(vec![1.0; n0], vec![n0]).unwrap();
    let u = CausalTensor::new(vec![0.1; n1], vec![n1]).unwrap();
    let on = |spacing: [f64; 2]| {
        let data = m.data().clone();
        let metric = CubicalReggeGeometry::per_axis(spacing);
        Manifold::from_cubical_with_metric(m.complex().clone(), data, metric, 0)
    };
    assert!(wall_heat_flux(&on([H, H]), &registry, &t, 0.0, 1.0).is_ok());
    for bad in [-H, 0.0, f64::NAN, f64::INFINITY] {
        for spacing in [[bad, H], [H, bad]] {
            let m = on(spacing);
            for refused in [
                wall_heat_flux(&m, &registry, &t, 0.0, 1.0).map(|_| ()),
                viscous_surface_force(&m, &registry, &u, 0.1).map(|_| ()),
                dec_sample_velocity(&m, &u, &[0.3, 0.3]).map(|_| ()),
            ] {
                let err = refused.expect_err("a non-positive spacing must be refused");
                assert!(err.to_string().contains("positive spacing"), "{err}");
            }
        }
    }
}

#[test]
fn a_force_reference_beyond_the_scalar_range_gives_no_coefficient() {
    assert!(force_coefficient(2.7_f32, 1e20, 0.2).is_nan());
    assert!(force_coefficient(2.7_f64, 1e200, 0.2).is_nan());
}
