/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! CFD Stage 4 Group B5 — cut-cell solver wiring.
//!
//! The cut-cell registry lives on the geometry (immutable Stage-4 Context); every Hodge-star
//! read consults it, so the compiled stencils, the constrained Leray projection and the
//! codifferential all see the immersed body transparently — the solver itself needs no new
//! plumbing. These tests pin the two wiring guarantees:
//!
//! - **Transparency / non-breaking (B5, the B6 reduction):** a geometry carrying an *empty*
//!   registry marches **bit-identically** to the plain geometry — the cut clip reduces to the
//!   Stage-3 wall clip, so the whole operator stack is unchanged when no body is present.
//! - **Active + stable:** a registry that removes interior cells changes the star yet keeps a
//!   convergent, divergence-free projected march (the cut star feeds the masked CG correctly).

use deep_causality_cfd::{BodyForceOneForm, DecNsSolver};
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::{
    CellularComplex, ChainComplex, CubicalReggeGeometry, CutCellRegistry, LatticeCell,
    LatticeComplex, Manifold,
};

const NU: f64 = 0.1;
const HEIGHT: f64 = 1.0;

/// A Poiseuille channel manifold (periodic-x, wall-y) over a `uniform(h)` metric, optionally
/// carrying a cut-cell registry.
fn channel_manifold(
    ny: usize,
    registry: Option<CutCellRegistry<2, f64>>,
) -> Manifold<LatticeComplex<2, f64>, f64> {
    let h = HEIGHT / (ny - 1) as f64;
    let lattice = LatticeComplex::<2, f64>::new([4, ny], [true, false]);
    let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    let mut metric: CubicalReggeGeometry<2, f64> = CubicalReggeGeometry::uniform(h);
    if let Some(reg) = registry {
        metric = metric.with_cut_cells(reg);
    }
    Manifold::from_cubical_with_metric(lattice, data, metric, 0)
}

/// March the channel `steps` steps from rest under the Poiseuille body force; return the final
/// edge-cochain state vector.
fn march(m: &Manifold<LatticeComplex<2, f64>, f64>, ny: usize, steps: usize) -> Vec<f64> {
    let h = HEIGHT / (ny - 1) as f64;
    let g = 8.0 * NU;
    let n1 = m.complex().num_cells(1);
    let mut force = vec![0.0; n1];
    for (idx, cell) in m.complex().iter_cells(1).enumerate() {
        if cell.orientation().trailing_zeros() as usize == 0 {
            force[idx] = g * h;
        }
    }
    let force = BodyForceOneForm::new(CausalTensor::new(force, vec![n1]).unwrap(), m).unwrap();

    let dt = 0.5 * h * h / (4.0 * NU);
    let solver = DecNsSolver::new(m, NU, dt, Some(&force)).unwrap();
    let n0 = m.complex().num_cells(0);
    let rest = CausalTensor::new(vec![0.0; 2 * n0], vec![2 * n0]).unwrap();
    let mut state = solver.seed_from_vertex_vectors(&rest).unwrap();
    for _ in 0..steps {
        state = solver.step(&state).unwrap().into_state();
    }
    state.as_one_form().as_slice().to_vec()
}

/// March as [`march`], but with projection warm start enabled on the solver.
fn march_warm(m: &Manifold<LatticeComplex<2, f64>, f64>, ny: usize, steps: usize) -> Vec<f64> {
    let h = HEIGHT / (ny - 1) as f64;
    let g = 8.0 * NU;
    let n1 = m.complex().num_cells(1);
    let mut force = vec![0.0; n1];
    for (idx, cell) in m.complex().iter_cells(1).enumerate() {
        if cell.orientation().trailing_zeros() as usize == 0 {
            force[idx] = g * h;
        }
    }
    let force = BodyForceOneForm::new(CausalTensor::new(force, vec![n1]).unwrap(), m).unwrap();
    let dt = 0.5 * h * h / (4.0 * NU);
    let solver = DecNsSolver::new(m, NU, dt, Some(&force))
        .unwrap()
        .with_warm_start();
    let n0 = m.complex().num_cells(0);
    let rest = CausalTensor::new(vec![0.0; 2 * n0], vec![2 * n0]).unwrap();
    let mut state = solver.seed_from_vertex_vectors(&rest).unwrap();
    for _ in 0..steps {
        state = solver.step(&state).unwrap().into_state();
    }
    state.as_one_form().as_slice().to_vec()
}

/// Warm start changes only the CG iteration count, so a warm-started march tracks the cold march to
/// within the projection tolerance over a wall-bounded (no-slip) channel.
#[test]
fn warm_start_matches_the_cold_march() {
    let ny = 9;
    let steps = 40;
    let m = channel_manifold(ny, None);
    let cold = march(&m, ny, steps);
    let warm = march_warm(&m, ny, steps);
    assert_eq!(cold.len(), warm.len());
    let max_diff = cold
        .iter()
        .zip(warm.iter())
        .fold(0.0_f64, |acc, (a, b)| acc.max((a - b).abs()));
    assert!(
        max_diff < 1e-8,
        "warm-started march diverged from cold by {max_diff:e}"
    );
}

#[test]
fn empty_registry_marches_bit_identically_to_plain_geometry() {
    let ny = 9;
    let steps = 60;

    let plain = channel_manifold(ny, None);
    let with_empty = channel_manifold(ny, Some(CutCellRegistry::<2, f64>::new()));

    let a = march(&plain, ny, steps);
    let b = march(&with_empty, ny, steps);

    assert_eq!(a.len(), b.len());
    for (i, (x, y)) in a.iter().zip(b.iter()).enumerate() {
        // The empty-registry star is the 2^{-b} wall clip to the last bit (powers of two are
        // exact), so the entire march is bit-identical.
        assert!(
            (x - y).abs() <= 1e-15 * (1.0 + x.abs()),
            "edge {i}: plain {x} != empty-registry {y} — the wiring must be a no-op when empty"
        );
    }
}

#[test]
fn immersed_solid_block_enforces_no_slip_and_no_penetration() {
    // A periodic box with a 2×2 immersed solid block, driven by a uniform x body force. B4's
    // staircase no-slip pins every edge incident to the solid block to zero; the flow goes
    // around it and stays divergence-free.
    let n = 8;
    let h = 1.0;
    let nu = 0.1;
    let lattice = LatticeComplex::<2, f64>::square_torus(n);

    let mut reg = CutCellRegistry::<2, f64>::new();
    for base in [[3, 3], [3, 4], [4, 3], [4, 4]] {
        let cell = LatticeCell::<2>::new(base, 0b11);
        let idx = lattice.cells(2).position(|c| c == cell).unwrap();
        reg.insert(idx, deep_causality_topology::CutCell::<2, f64>::solid(1.0));
    }
    let pinned = reg.solid_incident_edges(&lattice);
    assert!(!pinned.is_empty(), "the solid block must constrain edges");

    let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    let metric = CubicalReggeGeometry::<2, f64>::uniform(h).with_cut_cells(reg);
    let m = Manifold::from_cubical_with_metric(lattice, data, metric, 0);

    let n1 = m.complex().num_cells(1);
    let mut force = vec![0.0; n1];
    for (idx, cell) in m.complex().iter_cells(1).enumerate() {
        if cell.orientation().trailing_zeros() as usize == 0 {
            force[idx] = 0.2 * h;
        }
    }
    let force = BodyForceOneForm::new(CausalTensor::new(force, vec![n1]).unwrap(), &m).unwrap();
    let dt = 0.2;
    let solver = DecNsSolver::new(&m, nu, dt, Some(&force)).unwrap();
    let n0 = m.complex().num_cells(0);
    let rest = CausalTensor::new(vec![0.0; 2 * n0], vec![2 * n0]).unwrap();
    let mut state = solver.seed_from_vertex_vectors(&rest).unwrap();

    for _ in 0..15 {
        let out = solver.step(&state).expect("immersed march must converge");
        assert!(
            out.divergence_residual() < 1e-8,
            "immersed projection lost divergence-freeness: {}",
            out.divergence_residual()
        );
        state = out.into_state();
    }

    // Every solid-incident edge is held at zero by the no-slip / no-penetration constraint.
    let field = state.as_one_form();
    for &e in &pinned {
        assert!(
            field.as_slice()[e].abs() < 1e-10,
            "edge {e} on the immersed body should be pinned to zero, got {}",
            field.as_slice()[e]
        );
    }
    // The flow is non-trivial somewhere away from the body (the force drives it).
    let max = field.as_slice().iter().fold(0.0_f64, |m, v| m.max(v.abs()));
    assert!(
        max > 1e-3,
        "the body force should drive a non-trivial flow, max {max}"
    );
}

#[test]
fn aperture_resolved_disk_marches_divergence_free_with_body_no_slip() {
    use deep_causality_topology::Primitive;
    // A periodic box with an immersed disk built from a primitive (genuine Cut cells, so the
    // aperture-resolved path is active), driven by a uniform x body force. The weighted cut-face
    // rows are enforced on the STATE every step via the weighted re-entry projection — the property
    // the per-stage rate projection alone cannot guarantee (the re-entry's gradient correction would
    // otherwise reintroduce wall slip). The march stays divergence-free throughout.
    let n = 12;
    let h = 1.0;
    let nu = 0.1;
    let lattice = LatticeComplex::<2, f64>::square_torus(n);
    let metric_base = CubicalReggeGeometry::<2, f64>::uniform(h);
    let disk = Primitive::<2, f64>::ball([6.0, 6.0], 2.5);
    let reg = CutCellRegistry::from_primitive(&lattice, &metric_base, &disk).unwrap();
    assert!(
        !reg.cut_face_constraints(&metric_base, &lattice)
            .unwrap()
            .is_empty(),
        "the disk primitive must produce aperture-resolved cut-face rows"
    );

    let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    let metric = CubicalReggeGeometry::<2, f64>::uniform(h).with_cut_cells(reg);
    let m = Manifold::from_cubical_with_metric(lattice, data, metric, 0);

    let n1 = m.complex().num_cells(1);
    let mut force = vec![0.0; n1];
    for (idx, cell) in m.complex().iter_cells(1).enumerate() {
        if cell.orientation().trailing_zeros() as usize == 0 {
            force[idx] = 0.2 * h;
        }
    }
    let force = BodyForceOneForm::new(CausalTensor::new(force, vec![n1]).unwrap(), &m).unwrap();
    let dt = 0.2;
    let solver = DecNsSolver::new(&m, nu, dt, Some(&force)).unwrap();
    let n0 = m.complex().num_cells(0);
    let rest = CausalTensor::new(vec![0.0; 2 * n0], vec![2 * n0]).unwrap();
    let mut state = solver.seed_from_vertex_vectors(&rest).unwrap();

    // March well past the transient toward steady: the tangential-only constraint set stays
    // well-conditioned (no closed-body no-penetration rank-deficiency), so the projection converges
    // every step over a long run — the regime the thousands-of-steps cylinder validation needs.
    for _ in 0..40 {
        let out = solver
            .step(&state)
            .expect("aperture-resolved march must converge");
        assert!(
            out.divergence_residual() < 1e-8,
            "aperture-resolved projection lost divergence-freeness: {}",
            out.divergence_residual()
        );
        state = out.into_state();
    }

    // The aperture-resolved tangential no-slip holds on the STATE: every tangential cut-face row
    // residual Σ wₑ uₑ − target ≈ 0 to the projection tolerance. (No-penetration is carried in
    // aggregate by the solid-interior pins + divergence-freeness, not as an explicit row.)
    use deep_causality_topology::CutConstraintKind;
    let u = state.as_one_form().as_slice();
    let rows = m
        .metric()
        .unwrap()
        .cut_registry()
        .unwrap()
        .cut_face_constraints(m.metric().unwrap(), m.complex())
        .unwrap();
    let mut checked = 0;
    for row in rows
        .iter()
        .filter(|r| r.kind() == CutConstraintKind::Tangential)
    {
        let mut s = 0.0;
        for &(e, w) in row.entries() {
            s += w * u[e];
        }
        assert!(
            (s - row.target()).abs() < 1e-6,
            "aperture-resolved tangential row not satisfied on the marched state: residual {}",
            s - row.target()
        );
        checked += 1;
    }
    assert!(checked > 0, "the disk must produce tangential no-slip rows");
    let max = u.iter().fold(0.0_f64, |mx, v| mx.max(v.abs()));
    assert!(
        max > 1e-3,
        "the body force should drive a non-trivial flow, max {max}"
    );
}

#[test]
fn aperture_resolved_warm_start_matches_cold_march() {
    use deep_causality_topology::Primitive;
    // The per-stage projection warm-starts BOTH the φ potential and the λ (cut-face multiplier)
    // block. On an aperture-resolved body that changes only the CG iteration count, not the marched
    // result: a warm-started march must track the cold march to within the projection tolerance.
    let n = 12;
    let h = 1.0;
    let nu = 0.1;
    let lattice = LatticeComplex::<2, f64>::square_torus(n);
    let metric_base = CubicalReggeGeometry::<2, f64>::uniform(h);
    let disk = Primitive::<2, f64>::ball([6.0, 6.0], 2.5);
    let reg = CutCellRegistry::from_primitive(&lattice, &metric_base, &disk).unwrap();
    let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    let metric = CubicalReggeGeometry::<2, f64>::uniform(h).with_cut_cells(reg);
    let m = Manifold::from_cubical_with_metric(lattice, data, metric, 0);

    let n1 = m.complex().num_cells(1);
    let mut force = vec![0.0; n1];
    for (idx, cell) in m.complex().iter_cells(1).enumerate() {
        if cell.orientation().trailing_zeros() as usize == 0 {
            force[idx] = 0.2 * h;
        }
    }
    let force = BodyForceOneForm::new(CausalTensor::new(force, vec![n1]).unwrap(), &m).unwrap();
    let dt = 0.2;
    let n0 = m.complex().num_cells(0);
    let rest = CausalTensor::new(vec![0.0; 2 * n0], vec![2 * n0]).unwrap();

    let march = |warm: bool| -> Vec<f64> {
        let solver = {
            let s = DecNsSolver::new(&m, nu, dt, Some(&force)).unwrap();
            if warm { s.with_warm_start() } else { s }
        };
        let mut state = solver.seed_from_vertex_vectors(&rest).unwrap();
        for _ in 0..20 {
            state = solver.step(&state).unwrap().into_state();
        }
        state.as_one_form().as_slice().to_vec()
    };

    let cold = march(false);
    let warm = march(true);
    let gap = cold
        .iter()
        .zip(warm.iter())
        .fold(0.0_f64, |acc, (a, b)| acc.max((a - b).abs()));
    assert!(
        gap < 1e-8,
        "φ+λ warm-started aperture-resolved march diverged from cold by {gap:e}"
    );
}

#[test]
fn tiny_cut_cells_are_inherently_small_cell_stable() {
    // B1–B3 finding. Four deliberately tiny (0.1%-wetted) **free** cut cells meet at a shared
    // vertex — the classic small-cell hazard: cut↔cut edges stay free (the no-slip set pins
    // only solid-incident edges) and the shared vertex's dual mass s0 → 0. In a finite-volume
    // cut-cell solver this collapses the explicit time step and needs a Berger–Helzel /
    // Colella–Graves–Modiano stabilizer.
    //
    // It does NOT here: the cut Hodge star is a *consistent metric clip*, so the codifferential
    // δ = M⁻¹ ∂ M cancels it across grades — a sliver vertex (s0 ≈ ε) is fed by sliver edges
    // (s1 ≈ ε), so the δ entries are s1/s0 ≈ O(1) and the operator never goes stiff. A seeded
    // field therefore decays viscously and stably even at a normal time step, with no
    // stabilizer (the same "the structure-preserving discretisation dissolves the problem"
    // pattern as the graded-metric order study).
    //
    // The cell-merging stabilizer is implemented and available (`with_cell_merging`, B1/B2 —
    // flux-redistribution does not fit the projected-rate formulation), and this also checks it
    // preserves the stable, divergence-free decay rather than perturbing it.
    let n = 8;
    let h = 1.0;
    let nu = 0.1;
    let dt = 0.3; // a normal time step; a finite-volume sliver would force dt ~ ε·dt here.

    let run = |merge: Option<f64>, steps: usize| -> (bool, f64, f64) {
        let lattice = LatticeComplex::<2, f64>::square_torus(n);
        let top_idx = |base: [usize; 2]| {
            lattice
                .cells(2)
                .position(|c| *c.position() == base && c.cell_dim() == 2)
                .unwrap()
        };
        let mut reg = CutCellRegistry::<2, f64>::new();
        // Four 0.1%-wetted cut cells around vertex [4,4]; cut↔cut edges stay free.
        for b in [[3, 3], [3, 4], [4, 3], [4, 4]] {
            reg.insert(
                top_idx(b),
                deep_causality_topology::CutCell::<2, f64>::cut(
                    1.0,
                    1.0e-3,
                    [[1.0, 1.0], [1.0, 1.0]],
                    Vec::new(),
                ),
            );
        }
        if let Some(a) = merge {
            reg = reg.with_cell_merging(a);
        }

        let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();
        let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
        let metric = CubicalReggeGeometry::<2, f64>::uniform(h).with_cut_cells(reg);
        let m = Manifold::from_cubical_with_metric(lattice, data, metric, 0);

        // No body force: a seeded velocity field should simply decay viscously. On a clean grid
        // that is unconditionally stable at this dt; the sliver duals make the explicit viscous
        // operator stiff enough to diverge instead — which the cell-merging floor prevents.
        // (A fully-periodic body force would accelerate the mean flow and abort on the advective
        // CFL regardless of cut cells, masking the effect under test.)
        let solver = DecNsSolver::new(&m, nu, dt, None).unwrap();

        let n0 = m.complex().num_cells(0);
        let mut seed = vec![0.0; 2 * n0];
        for (v, cell) in m.complex().iter_cells(0).enumerate() {
            let p = cell.position();
            seed[2 * v] = ((p[0] + 2 * p[1]) as f64).sin();
            seed[2 * v + 1] = ((2 * p[0] + p[1]) as f64).cos();
        }
        let mut state = solver
            .seed_from_vertex_vectors(&CausalTensor::new(seed, vec![2 * n0]).unwrap())
            .unwrap();

        let speed = |s: &[f64]| s.iter().fold(0.0_f64, |m, v| m.max(v.abs()));
        let seed_speed = speed(state.as_one_form().as_slice());
        let mut worst_div = 0.0_f64;
        let mut peak_ratio = 1.0_f64;
        for _ in 0..steps {
            match solver.step(&state) {
                Ok(out) => {
                    worst_div = worst_div.max(out.divergence_residual());
                    state = out.into_state();
                }
                Err(_) => return (false, worst_div, peak_ratio), // CFL abort ⇒ not stable.
            }
            let s = state.as_one_form();
            if !s.as_slice().iter().all(|v| v.is_finite()) {
                return (false, worst_div, f64::INFINITY);
            }
            peak_ratio = peak_ratio.max(speed(s.as_slice()) / seed_speed);
        }
        (true, worst_div, peak_ratio)
    };

    // Unstabilized: the sliver does NOT destabilise the explicit march — it stays finite and
    // the speed never amplifies (the clip cancels in δ, so no small-cell CFL collapse). The
    // tiny masses do degrade the masked-CG projection's conditioning, so divergence-freeness is
    // only loosely held.
    let (finite, div, peak) = run(None, 300);
    eprintln!("# unstabilized: finite={finite}, worst_div={div:.3e}, peak_ratio={peak:.3}");
    assert!(
        finite,
        "the clip-based cut star must march a tiny cut cell stably with no stabilizer"
    );
    assert!(
        peak < 2.0,
        "a viscous decay must not amplify; peak speed ratio {peak}"
    );

    // Cell-merging restores the projection conditioning: finite, non-amplifying, AND tightly
    // divergence-free. This is where the stabilizer earns its place in this formulation — not
    // for explicit CFL (inherently fine) but for the masked-CG projection on sliver masses.
    let (m_finite, m_div, m_peak) = run(Some(0.5), 300);
    eprintln!("# cell-merging: finite={m_finite}, worst_div={m_div:.3e}, peak_ratio={m_peak:.3}");
    assert!(m_finite, "cell-merging must keep the march finite");
    assert!(
        m_peak < 2.0,
        "cell-merging must not amplify; peak speed ratio {m_peak}"
    );
    assert!(
        m_div < div,
        "cell-merging must improve the projection's divergence-freeness ({m_div:.3e} vs {div:.3e})"
    );
}

#[test]
fn axis_aligned_solid_layer_reproduces_the_wall_poiseuille() {
    // B6 — marched equivalence: an axis-aligned **solid layer reproduces the wall solver**. The
    // channel keeps its real bottom wall (vertex y = 0) and its top cell row is marked immersed
    // **solid**, so B4's staircase no-slip pins the x-edge at vertex row `ny-2` to zero — a
    // Dirichlet wall sitting exactly on a vertex row, just like a real wall. The fluid below must
    // therefore develop the **exact** Poiseuille parabola for the reduced height
    // `H' = (ny-2)·h` — the same analytic profile the vertex-collocated wall solver is validated
    // against (`poiseuille_tests`), to rounding. That the immersed solid layer and a real wall
    // yield the identical exact steady state *is* the marched equivalence.
    let ny = 9;
    let h = HEIGHT / (ny - 1) as f64;
    let h_fluid = (ny - 2) as f64 * h; // walls at vertex 0 (real) and vertex ny-2 (immersed solid).

    let lattice = LatticeComplex::<2, f64>::new([4, ny], [true, false]);
    let mut reg = CutCellRegistry::<2, f64>::new();
    for i in 0..4 {
        let cell = LatticeCell::<2>::new([i, ny - 2], 0b11);
        let idx = lattice.cells(2).position(|c| c == cell).unwrap();
        reg.insert(idx, deep_causality_topology::CutCell::<2, f64>::solid(1.0));
    }
    let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    let metric = CubicalReggeGeometry::<2, f64>::uniform(h).with_cut_cells(reg);
    let m = Manifold::from_cubical_with_metric(lattice, data, metric, 0);

    let g = 8.0 * NU;
    let n1 = m.complex().num_cells(1);
    let mut force = vec![0.0; n1];
    for (idx, cell) in m.complex().iter_cells(1).enumerate() {
        if cell.orientation().trailing_zeros() as usize == 0 {
            force[idx] = g * h;
        }
    }
    let force = BodyForceOneForm::new(CausalTensor::new(force, vec![n1]).unwrap(), &m).unwrap();
    let dt = 0.5 * h * h / (4.0 * NU);
    let solver = DecNsSolver::new(&m, NU, dt, Some(&force)).unwrap();
    let n0 = m.complex().num_cells(0);
    let rest = CausalTensor::new(vec![0.0; 2 * n0], vec![2 * n0]).unwrap();
    let mut state = solver.seed_from_vertex_vectors(&rest).unwrap();

    // March to stationarity (early-exit on a settled field).
    let mut previous = state.as_one_form().as_slice().to_vec();
    for _ in 0..20_000 {
        state = solver.step(&state).unwrap().into_state();
        let now = state.as_one_form().as_slice();
        let delta = now
            .iter()
            .zip(previous.iter())
            .fold(0.0f64, |acc, (a, b)| acc.max((a - b).abs()));
        if delta < 1e-13 {
            break;
        }
        previous = now.to_vec();
    }

    // Every x-edge matches the exact parabola for the immersed-wall height; the immersed wall
    // (vertex ny-2) and the solid rows above are zero.
    let u = state.as_one_form().as_slice();
    let mut err = 0.0f64;
    for (idx, cell) in m.complex().iter_cells(1).enumerate() {
        if cell.orientation().trailing_zeros() as usize != 0 {
            continue;
        }
        let y = cell.position()[1] as f64 * h;
        let exact = if y <= h_fluid {
            (g / (2.0 * NU)) * y * (h_fluid - y) * h
        } else {
            0.0
        };
        err = err.max((u[idx] - exact).abs() / h);
    }
    assert!(
        err < 1e-8,
        "solid-layer Poiseuille profile error {err:e} — the immersed solid layer must act as a wall"
    );
}

#[test]
fn solid_cell_registry_keeps_a_convergent_divergence_free_march() {
    let ny = 9;
    let lattice = LatticeComplex::<2, f64>::new([4, ny], [true, false]);

    // Remove one interior top cell (base [1, 3]); the cut star shrinks the surrounding dual
    // volumes. No cut-face BC yet (that is B4) — this only pins that B5 keeps the projection
    // well-posed and divergence-free under a cut star.
    let mut reg = CutCellRegistry::<2, f64>::new();
    let solid = LatticeCell::<2>::new([1, 3], 0b11);
    let idx = lattice.cells(2).position(|c| c == solid).unwrap();
    reg.insert(idx, deep_causality_topology::CutCell::<2, f64>::solid(1.0));

    let m = channel_manifold(ny, Some(reg));
    let h = HEIGHT / (ny - 1) as f64;
    let g = 8.0 * NU;
    let n1 = m.complex().num_cells(1);
    let mut force = vec![0.0; n1];
    for (i, cell) in m.complex().iter_cells(1).enumerate() {
        if cell.orientation().trailing_zeros() as usize == 0 {
            force[i] = g * h;
        }
    }
    let force = BodyForceOneForm::new(CausalTensor::new(force, vec![n1]).unwrap(), &m).unwrap();
    let dt = 0.5 * h * h / (4.0 * NU);
    let solver = DecNsSolver::new(&m, NU, dt, Some(&force)).unwrap();
    let n0 = m.complex().num_cells(0);
    let rest = CausalTensor::new(vec![0.0; 2 * n0], vec![2 * n0]).unwrap();
    let mut state = solver.seed_from_vertex_vectors(&rest).unwrap();

    for _ in 0..40 {
        let out = solver.step(&state).expect("cut-star march must converge");
        // The projected field stays divergence-free at the solve tolerance every step.
        assert!(
            out.divergence_residual() < 1e-8,
            "cut-star projection lost divergence-freeness: {}",
            out.divergence_residual()
        );
        state = out.into_state();
    }
    // The state is finite throughout.
    assert!(state.as_one_form().as_slice().iter().all(|v| v.is_finite()));
}

#[test]
fn staircase_noslip_on_a_cut_cell_body_pins_the_solid_ring_and_marches() {
    use deep_causality_topology::Primitive;
    // `with_staircase_noslip` flips an aperture-resolved cut-cell body (genuine Cut cells) to the
    // staircase mechanism: the weighted cut-face rows are dropped and the full solid-incident edge
    // ring is pinned. The march must still converge and stay divergence-free, with the solid-interior
    // edges pinned to zero.
    let n = 12;
    let h = 1.0;
    let nu = 0.1;
    let lattice = LatticeComplex::<2, f64>::square_torus(n);
    let metric_base = CubicalReggeGeometry::<2, f64>::uniform(h);
    let disk = Primitive::<2, f64>::ball([6.0, 6.0], 2.5);
    let reg = CutCellRegistry::from_primitive(&lattice, &metric_base, &disk).unwrap();
    let solid = reg.solid_incident_edges(&lattice);
    assert!(!solid.is_empty(), "the disk must have a solid interior");

    let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    let metric = CubicalReggeGeometry::<2, f64>::uniform(h).with_cut_cells(reg);
    let m = Manifold::from_cubical_with_metric(lattice, data, metric, 0);

    let n1 = m.complex().num_cells(1);
    let mut force = vec![0.0; n1];
    for (idx, cell) in m.complex().iter_cells(1).enumerate() {
        if cell.orientation().trailing_zeros() as usize == 0 {
            force[idx] = 0.2 * h;
        }
    }
    let force = BodyForceOneForm::new(CausalTensor::new(force, vec![n1]).unwrap(), &m).unwrap();
    let dt = 0.2;
    let solver = DecNsSolver::new(&m, nu, dt, Some(&force))
        .unwrap()
        .with_staircase_noslip();
    let n0 = m.complex().num_cells(0);
    let rest = CausalTensor::new(vec![0.0; 2 * n0], vec![2 * n0]).unwrap();
    let mut state = solver.seed_from_vertex_vectors(&rest).unwrap();

    for _ in 0..15 {
        let out = solver
            .step(&state)
            .expect("staircase cut-cell march must converge");
        assert!(
            out.divergence_residual() < 1e-8,
            "staircase projection lost divergence-freeness: {}",
            out.divergence_residual()
        );
        state = out.into_state();
    }

    // The staircase set pins every solid-incident edge to zero on the state.
    let u = state.as_one_form().as_slice();
    for &e in &solid {
        assert!(
            u[e].abs() < 1e-9,
            "staircase no-slip must pin solid edge {e} to zero, got {}",
            u[e]
        );
    }
    let max = u.iter().fold(0.0_f64, |mx, v| mx.max(v.abs()));
    assert!(max > 1e-3, "the body force should drive a non-trivial flow");
}

/// Marches a body-forced flow on a periodic box past `disk` and returns, for every cell the body
/// cuts, its fragment count and the largest component of the velocity at the mean centroid of the
/// fragments, interpolated between the edges of the cell.
fn residual_flow_in_cut_cells(
    spacing: [f64; 2],
    disk: deep_causality_topology::Primitive<2, f64>,
) -> std::collections::BTreeMap<[usize; 2], (usize, f64)> {
    let n = 12;
    let lattice = LatticeComplex::<2, f64>::square_torus(n);
    let base = CubicalReggeGeometry::<2, f64>::per_axis(spacing);
    let reg = CutCellRegistry::from_primitive(&lattice, &base, &disk).unwrap();
    let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    let metric = base.with_cut_cells(reg.clone().with_cell_merging(0.25));
    let m = Manifold::from_cubical_with_metric(lattice, data, metric, 0);

    let edges: Vec<_> = m.complex().iter_cells(1).collect();
    let force = edges
        .iter()
        .map(|e| [0.2, 0.05][e.orientation().trailing_zeros() as usize])
        .collect();
    let force = CausalTensor::new(force, vec![edges.len()]).unwrap();
    let force = BodyForceOneForm::new(force, &m).unwrap();
    let solver = DecNsSolver::new(&m, 0.1, 0.05, Some(&force)).unwrap();
    let n0 = m.complex().num_cells(0);
    let rest = CausalTensor::new(vec![0.0; 2 * n0], vec![2 * n0]).unwrap();
    let mut state = solver.seed_from_vertex_vectors(&rest).unwrap();
    for _ in 0..20 {
        let out = solver.step(&state).expect("the march converges");
        assert!(out.divergence_residual() < 1e-8);
        state = out.into_state();
    }

    let u = state.as_one_form().as_slice();
    assert!(u.iter().fold(0.0f64, |a, v| a.max(v.abs())) > 1e-2);
    let cells: Vec<_> = m.complex().iter_cells(2).collect();
    let mut residual = std::collections::BTreeMap::new();
    for (&id, cut) in reg.iter().filter(|(_, c)| c.class().is_cut()) {
        let p = *cells[id].position();
        let area: f64 = cut.fragments().iter().map(|f| f.area()).sum();
        let upper: [f64; 2] = std::array::from_fn(|a| {
            let centroids = cut.fragments().iter().map(|f| f.centroid()[a] * f.area());
            centroids.sum::<f64>() / area / spacing[a] - p[a] as f64
        });
        for axis in 0..2 {
            let at_the_wall: f64 = (0..2)
                .map(|side| {
                    let mut q = p;
                    q[1 - axis] = (q[1 - axis] + side) % n;
                    let edge = LatticeCell::<2>::new(q, 1 << axis);
                    let id = edges.iter().position(|e| *e == edge).expect("on the torus");
                    [1.0 - upper[1 - axis], upper[1 - axis]][side] * u[id]
                })
                .sum();
            let cell = residual.entry(p).or_insert((cut.fragments().len(), 0.0f64));
            cell.1 = cell.1.max(at_the_wall.abs());
        }
    }
    residual
}

#[test]
fn a_body_inside_one_cell_stops_the_flow_there() {
    let disk = deep_causality_topology::Primitive::ball([5.4, 6.5], 0.3);
    let residual = residual_flow_in_cut_cells([1.0, 1.0], disk);
    let [(cell, &(fragments, speed))] = residual.iter().collect::<Vec<_>>()[..] else {
        panic!("one cut cell expected, got {residual:?}");
    };
    assert_eq!((*cell, fragments), ([5, 6], 4));
    assert!(speed < 1e-6, "{residual:?}");
}

#[test]
fn a_thin_body_with_both_sides_in_one_cell_stops_the_flow_there() {
    let disk = deep_causality_topology::Primitive::ball([1.17, 6.47], 0.4);
    let residual = residual_flow_in_cut_cells([0.2, 1.0], disk);
    // The cell under the disk centre sees the top and the bottom of the disk.
    let (fragments, speed) = residual[&[5, 6]];
    assert_eq!(fragments, 2);
    assert!(speed < 1e-6, "{residual:?}");
}

/// A lattice of unit spacing around `body`.
fn lattice_around<const D: usize>(
    shape: [usize; D],
    periodic: [bool; D],
    body: deep_causality_topology::Primitive<D, f64>,
) -> Manifold<LatticeComplex<D, f64>, f64> {
    let lattice = LatticeComplex::<D, f64>::new(shape, periodic);
    let metric = CubicalReggeGeometry::uniform(1.0);
    let registry = CutCellRegistry::from_primitive(&lattice, &metric, &body).unwrap();
    let total: usize = (0..=D).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    let metric = metric.with_cut_cells(registry.with_cell_merging(0.25));
    Manifold::from_cubical_with_metric(lattice, data, metric, 0)
}

/// The state after `steps` steps from the uniform seed `velocity`.
fn after_a_uniform_seed<const D: usize>(
    m: &Manifold<LatticeComplex<D, f64>, f64>,
    solver: &DecNsSolver<'_, D, f64>,
    velocity: [f64; D],
    steps: usize,
) -> Vec<f64> {
    let len = D * m.complex().num_cells(0);
    let seed = (0..len).map(|i| velocity[i % D]);
    let seed = CausalTensor::new(seed.collect(), vec![len]).unwrap();
    let mut state = solver.seed_from_vertex_vectors(&seed).unwrap();
    for _ in 0..steps {
        state = solver.step(&state).unwrap().into_state();
    }
    state.as_one_form().as_slice().to_vec()
}

/// A body on a free-slip face: the face is released in the fluid, and the body stays at rest, also
/// under a force on every edge.
#[test]
fn a_free_slip_face_frees_the_fluid_and_not_the_body() {
    use deep_causality_cfd::{BodyForceZone, SlipWall};
    use deep_causality_topology::Primitive;
    let m = lattice_around([12, 7], [true, false], Primitive::ball([5.5, 0.0], 2.6));
    let edges: Vec<_> = m.complex().iter_cells(1).collect();
    let registry = m.metric().unwrap().cut_registry().unwrap();
    let solid = registry.solid_incident_edges(m.complex());
    // In the solid on both sides, so that no cut-face row governs it.
    let inside = edges
        .iter()
        .position(|e| e.orientation() == 1 && *e.position() == [5, 0])
        .unwrap();
    assert!(solid.contains(&inside));

    let zones = || {
        let force = edges.iter().map(|e| f64::from(e.orientation() == 1));
        let force = CausalTensor::new(force.collect(), vec![edges.len()]).unwrap();
        (SlipWall::new(1, false).unwrap(), BodyForceZone::new(force))
    };
    let resolved = DecNsSolver::with_zones(&m, NU, 0.05, zones()).unwrap();
    let staircase = DecNsSolver::with_zones(&m, NU, 0.05, zones())
        .unwrap()
        .with_staircase_noslip();
    for solver in [resolved, staircase] {
        let u = after_a_uniform_seed(&m, &solver, [0.0, 0.0], 4);
        assert_eq!(u[inside], 0.0, "the edge inside the body moves");
        for (e, u) in edges.iter().zip(&u) {
            // Away from the body: free on the slip face, at rest on the no-slip wall.
            if e.orientation() == 1 && [0, 10].contains(&e.position()[0]) {
                match e.position()[1] {
                    0 => assert!(*u > 0.05, "slip face, {:?}: {u}", e.position()),
                    6 => assert_eq!(*u, 0.0, "no-slip wall, {:?}", e.position()),
                    _ => {}
                }
            }
        }
    }
}

/// Between an inflow, an outflow, a free-slip wall and a moving wall the staircase set pins the body
/// and the moving wall, whether it is chosen before or after the wall moves.
#[test]
fn the_staircase_no_slip_keeps_the_open_faces_released() {
    use deep_causality_cfd::{Inflow, Outflow, SlipWall};
    use deep_causality_topology::Primitive;
    let m = lattice_around([14, 10], [false, false], Primitive::ball([5.2, 4.7], 2.3));
    let registry = m.metric().unwrap().cut_registry().unwrap();
    let solid = registry.solid_incident_edges(m.complex());
    let open = || {
        let through = (
            Inflow::new(0, false, 1.0).unwrap(),
            Outflow::new(0, true).unwrap(),
        );
        let zones = (through, SlipWall::new(1, false).unwrap());
        DecNsSolver::with_zones(&m, NU, 0.05, zones).unwrap()
    };
    let wall = [0.5, 0.0];
    let before = open()
        .with_staircase_noslip()
        .with_moving_wall(1, true, wall)
        .unwrap();
    let after = open()
        .with_moving_wall(1, true, wall)
        .unwrap()
        .with_staircase_noslip();
    let [u, other] = [before, after].map(|solver| after_a_uniform_seed(&m, &solver, [1.0, 0.0], 3));
    let mut outflow = 0.0f64;
    for (edge, e) in m.complex().iter_cells(1).enumerate() {
        let (u, [x, y]) = (u[edge], *e.position());
        assert!((u - other[edge]).abs() < 1e-9, "edge {edge}");
        match (e.orientation(), x, y) {
            _ if solid.contains(&edge) => assert_eq!(u, 0.0, "body edge {x}, {y}"),
            (1, 0, 0..9) => assert_eq!(u, 1.0, "inflow edge {y}"),
            (1, _, 0) => assert!(u > 0.5, "slip edge {x}: {u}"),
            (1, 1.., 9) => assert_eq!(u, 0.5, "moving wall edge {x}"),
            (2, 13, _) => outflow = outflow.max(u.abs()),
            _ => {}
        }
    }
    assert!(outflow > 1e-3, "the outflow face is pinned: {outflow}");
}

/// Without cut cells the staircase set is the default set, also where an inflow enters along a no-slip
/// side wall.
#[test]
fn the_staircase_no_slip_changes_nothing_without_cut_cells() {
    use deep_causality_cfd::{Inflow, Outflow};
    use deep_causality_topology::Primitive;
    let m = lattice_around([9, 7], [false, false], Primitive::ball([50.0, 50.0], 1.0));
    assert!(m.metric().unwrap().cut_registry().unwrap().is_empty());
    let open = || {
        let zones = (
            Inflow::new(0, false, 1.0).unwrap(),
            Outflow::new(0, true).unwrap(),
        );
        DecNsSolver::with_zones(&m, NU, 0.05, zones).unwrap()
    };
    let [u, other] = [open(), open().with_staircase_noslip()]
        .map(|solver| after_a_uniform_seed(&m, &solver, [1.0, 0.5], 3));
    assert!(u.iter().any(|v| v.abs() > 0.5));
    assert_eq!(u, other);
}

/// The largest velocity along the surface of the body, read by the wall conditions of its cut faces.
fn slip_velocity<const D: usize>(m: &Manifold<LatticeComplex<D, f64>, f64>, u: &[f64]) -> f64 {
    use deep_causality_topology::CutConstraintKind;
    let metric = m.metric().unwrap();
    let registry = metric.cut_registry().unwrap();
    let rows = registry.cut_face_constraints(metric, m.complex()).unwrap();
    let tangential = rows
        .iter()
        .filter(|r| r.kind() == CutConstraintKind::Tangential);
    assert!(tangential.clone().count() > 0);
    tangential
        .map(|r| r.entries().iter().map(|&(e, w)| w * u[e]).sum::<f64>())
        .fold(0.0, |acc: f64, s| acc.max(s.abs()))
}

/// Where a body meets a no-slip wall, the wall alone holds the fluid at rest at some of the cut
/// faces. The conditions there are dependent; they still hold, and the pressure stays of the size of
/// the force that drives the flow.
#[test]
fn the_wall_condition_holds_where_a_body_meets_a_no_slip_wall() {
    use deep_causality_topology::Primitive;
    // A step, a disk on the wall and a disk in it.
    for body in [
        Primitive::halfspace([1.0, 0.0], 2.3),
        Primitive::ball([4.0, 1.0], 2.3),
        Primitive::ball([4.2, 1.1], 2.3),
    ] {
        let m = lattice_around([9, 9], [false, false], body);
        let edges = m.complex().iter_cells(1);
        let shear = edges.map(|e| match e.orientation() {
            1 => 1e-3 * e.position()[1] as f64,
            _ => 0.0,
        });
        let shear: Vec<f64> = shear.collect();
        let len = shear.len();
        let force = CausalTensor::new(shear, vec![len]).unwrap();
        let force = BodyForceOneForm::new(force, &m).unwrap();
        let solver = DecNsSolver::new(&m, NU, 0.1, Some(&force)).unwrap();
        let rest = vec![0.0; 2 * m.complex().num_cells(0)];
        let len = rest.len();
        let rest = CausalTensor::new(rest, vec![len]).unwrap();
        let mut state = solver.seed_from_vertex_vectors(&rest).unwrap();
        for _ in 0..20 {
            state = solver.step(&state).unwrap().into_state();
        }
        let u = state.as_one_form().as_slice();
        assert!(u.iter().any(|v| v.abs() > 1e-3));
        let slip = slip_velocity(&m, u);
        assert!(slip < 1e-9, "slip velocity {slip:e}");
        // The force is at most 8e-3 per unit volume and the box is 8 wide.
        let (bernoulli, _) = solver.pressure_diagnostic(&state).unwrap();
        for p in bernoulli.as_tensor().as_slice() {
            assert!(p.abs() < 8e-3 * 16.0, "pressure {p}");
        }
    }
}

/// In a gap thinner than a cell between a body and a no-slip wall, the vanishing divergence repeats
/// what the cut faces state. The projection still converges at its default tolerance.
#[test]
fn a_thin_gap_between_a_body_and_a_no_slip_wall_keeps_the_projection_solvable() {
    use deep_causality_topology::Primitive;
    for (center, radius) in [
        ([8.69, 7.91], 2.04),
        ([4.27, 8.52], 1.7),
        ([2.34, 7.9], 2.06),
    ] {
        let m = lattice_around([14, 11], [true, false], Primitive::ball(center, radius));
        let solver = DecNsSolver::new(&m, 0.01, 0.1, None).unwrap();
        let u = after_a_uniform_seed(&m, &solver, [1.0, 0.0], 3);
        assert!(u.iter().any(|v| v.abs() > 0.5));
        let slip = slip_velocity(&m, &u);
        assert!(slip < 1e-9, "disk at {center:?}: slip velocity {slip:e}");
    }
}

/// The flux of the inflow edge on a no-slip side wall leaves through the one free edge behind it, and
/// the flow leaves through the outflow face up to the side wall. Those edges belong to the cut faces
/// of a body on the wall.
#[test]
fn the_wall_condition_holds_next_to_an_inflow_and_an_outflow() {
    use deep_causality_cfd::{Inflow, Outflow};
    use deep_causality_topology::Primitive;
    for center in [3.4, 9.0] {
        let disk = Primitive::ball([center, 0.0], 1.6);
        let m = lattice_around([12, 8], [false, false], disk);
        let zones = (
            Inflow::new(0, false, 1.0).unwrap(),
            Outflow::new(0, true).unwrap(),
        );
        let solver = DecNsSolver::with_zones(&m, NU, 0.05, zones).unwrap();
        let u = after_a_uniform_seed(&m, &solver, [1.0, 0.5], 3);
        let slip = slip_velocity(&m, &u);
        assert!(slip < 1e-8, "body at {center}: slip velocity {slip:e}");
    }
}

/// A body cut on another spacing has its surface outside the cells of the solver's geometry.
#[test]
fn a_body_cut_on_another_spacing_is_refused() {
    use deep_causality_physics::PhysicsErrorEnum;
    use deep_causality_topology::Primitive;
    let lattice = LatticeComplex::<2, f64>::new([8, 8], [true, true]);
    let disk = Primitive::ball([4.1, 3.9], 1.7);
    let cut_on = CubicalReggeGeometry::uniform(1.0);
    let registry = CutCellRegistry::from_primitive(&lattice, &cut_on, &disk).unwrap();
    let total: usize = (0..=2).map(|k| lattice.num_cells(k)).sum();
    let data = CausalTensor::new(vec![0.0; total], vec![total]).unwrap();
    let metric = CubicalReggeGeometry::uniform(0.5).with_cut_cells(registry);
    let m = Manifold::from_cubical_with_metric(lattice, data, metric, 0);
    let error = DecNsSolver::new(&m, NU, 0.1, None).unwrap_err();
    assert!(
        matches!(&error.0, PhysicsErrorEnum::TopologyError(why) if why.contains("no-slip rows")),
        "{error:?}"
    );
}
