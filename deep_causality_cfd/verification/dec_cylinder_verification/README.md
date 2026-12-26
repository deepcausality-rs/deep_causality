# Isolated-cylinder validation — CFD Stage 4 (tasks D2/D3)

Flow past an isolated circular cylinder, assembled from the full Stage-4 boundary-zone stack,
measuring the shedding **Strouhal** number against the Williamson lineage and the **drag
coefficient** against the 2-D unconfined laminar consensus band (see "What it reports" below).

The domain is external flow: **west `Inflow`** (uniform `U`), **east `Outflow`** (pressure-reference,
zero-gradient), **`SlipWall`** top and bottom (no boundary layer on the lateral boundaries, but they
still confine the stream), and the **immersed cut cylinder**. The cylinder comes from `CutCellRegistry::from_primitive`,
which gives exact clipped volumes and apertures. Its no-slip is **aperture-resolved** by default: the
wall condition is the tangential cut-face constraint at the wetted surface inside each cut cell
(`add-aperture-resolved-noslip`), enforced on the marched state through the weighted Leray projector,
rather than the staircase set of solid-incident edges. Set `STAIRCASE=1` to fall back to the staircase
body for a side-by-side comparison on the same geometry. All zones compose through `with_zones`.

## What it reports

The harness streams a CSV (`step, t, max_speed, interior_div, v_probe`) and prints two summary lines
to stderr.

- **Strouhal** `St = f·D/U` from the wake probe's mean-crossing rate. Williamson gives
  `St(Re=100) ≈ 0.164`.
- **Drag** `C_d = F_x / (½ U² D)`, the **cycle mean** over the developed (second-half) window, split
  into the two parts of `DecNsSolver::body_force`: the **pressure** force, integrated over the wetted
  cut faces, and the **friction** force, the reversed reaction that enforces no-slip. The lift
  `C_l` and the `C_d` swing are reported alongside. Reference `C_d(Re=100) ≈ 1.314–1.370`, the spread
  of the eight published 2-D laminar values Parvar et al. (2023, arXiv:2303.09262) tabulate in their
  Table 1. Dröge–Verstappen (2005),
  Table II, is the secondary reference, for the pressure/friction split only: their cut-cell result
  is `C_d = 1.24 = 0.93` pressure `+ 0.31` friction, so friction is ≈ 25 % of `C_d`. That `1.24` is
  a single low-side cut-cell datum, not the lower edge of the band. These references describe an
  unbounded stream; the next section measures what the finite domain adds.

## Domain and grid study

`Re = 100`, aperture-resolved no-slip, `MERGE=0.25`, `CFL=0.4`; `CG_TOL=1e-6` except in the default
case. The comparison column is a separate finite-difference solver (staggered grid, cylinder imposed
by volume-fraction forcing) run on the same domain and boundary conditions, at the resolution in
parentheses. That solver and the position study below are
not part of this repository, so their numbers are external and only support the reading of the table.

| Domain | Cells/D | `St` | `C_d` (pressure + friction) | Comparison `St` | Comparison `C_d` |
|---|---|---|---|---|---|
| 8×8 D | 8 | 0.191 | 2.068 | | |
| 8×8 D | 12 | 0.198 | 1.953 (1.595 + 0.359) | | |
| 8×8 D | 16 | 0.203 | 1.835 (1.359 + 0.477) | 0.208 (32) | 1.842 (32) |
| 12×12 D (default) | 8 | 0.178 | 1.806 (1.304 + 0.502) | 0.189 (32) | 1.593 (32) |
| 12×12 D | 16 | 0.186 | 1.621 (1.191 + 0.430) | 0.189 (32) | 1.593 (32) |
| 24×24 D | 8 | 0.162 | 1.563 (1.116 + 0.447) | 0.174 (16) | 1.368 (16) |

- **Domain.** The slip walls and the uniform inflow confine the stream and raise both numbers. Behr,
  Hastreiter, Mittal & Tezduyar (1995), *Comput. Methods Appl. Mech. Engrg.* 123:309–316, measure the
  same trend with the lateral distance at `Re = 100`: `C_d` falls from 1.46 to 1.37 and `St` from
  0.171 to 0.162 between their nearest and farthest boundary.
- **Grid.** At 8 cells/D the drag is 13–14 % above the comparison solver on the 12×12 D and 24×24 D
  domains. At 16 cells/D it is within 2 % on the 8×8 D and 12×12 D domains.
- **Position.** The total drag varies by about ±2 % with the position of the cylinder relative to the
  grid lines, and the friction share by up to about ±12 % on coarse grids.

## Symmetry breaking

The discretisation, geometry, and inflow are all top-to-bottom symmetric. A symmetric march therefore
converges to the steady symmetric wake and never sheds, even though that wake is linearly unstable at
`Re ≥ ~47`. To break the symmetry, the harness seeds a uniform stream plus a small single-signed
transverse-velocity blob one diameter behind the cylinder. The seed projection makes it
divergence-free, and the blob tips the flow off the symmetric branch so the von-Kármán instability can grow.

## Running

```text
cargo run --release -p deep_causality_cfd --example dec_cylinder_verification
```

The swept parameters are read from the environment, so the Re-ladder and grid-refinement runs need no
recompile. Defaults are shown in parentheses.

| Variable      | Meaning                                  | Default |
|---------------|------------------------------------------|---------|
| `RE_D`        | Reynolds number `U·D/ν`                  | `100`   |
| `CELLS_PER_D` | grid resolution (cells across one D)     | `8`     |
| `LX_D`        | streamwise domain extent (diameters)     | `12`    |
| `LY_D`        | cross-stream domain extent (diameters)   | `12`    |
| `STEPS`       | number of time steps                     | `1500`  |
| `MERGE`       | cut-cell volume-fraction merge floor     | `0.25`  |
| `CFL`         | advective CFL number, `dt = CFL·h/U`     | `0.4`   |
| `CG_TOL`      | projection CG tolerance (unset = machine-eps) | unset |
| `CG_MAX_ITER` | projection CG iteration budget           | `30·(nx+ny)` |
| `STAIRCASE`   | `1` ⇒ staircase no-slip (else aperture-resolved) | `0` |

The projection CG's iteration count grows with the grid. The budget defaults to `30·(nx+ny)`, which
covers the finer grids; the library default of 1000 starves the solve past about 16 cells/D. Raise
`CG_MAX_ITER` if a run reports `open projection solve did not converge`.

### Performance

The solver projects with preconditioned conjugate gradient (no multigrid or FFT), so cost grows
steeply with the grid: each step runs several CG solves, and the iteration count per solve rises with
resolution. A 24-cells/D grid over a large domain is hours of wall time, and the default
machine-epsilon tolerance makes it worse by driving every solve to ~1e-15 on an ill-conditioned
cut-cell system. The harness enables projection **warm start** (`DecNsSolver::with_warm_start`): each per-stage CG
solve is seeded with the previous solve's potential, so it converges in a handful of iterations once
the flow develops. This is on by default here and is the dominant speedup (measured ~2.7× combined
with `CG_TOL` over a short run, more as the run lengthens). The remaining levers, in order of impact:

- **`CG_TOL=1e-6`** stops each solve once the residual is small enough for the physics (~1.7× faster
  per step at 16 cells/D; more at finer grids). The divergence floor relaxes from ~1e-15 to ~`CG_TOL`.
- **`STEPS`** sized to the physics. Shedding develops by `t ≈ 40–60`; at `dt = CFL·h/U` that is far
  fewer than the reference-run `STEPS`. Watch `v_probe` and stop once a few clean cycles are logged.
- **`CFL`** cuts the step count for the same physical time, but the flow accelerates to
  `max|u| ≈ 1.9 U` around the cylinder, so the advective limit binds near `CFL ≈ 0.45`. Keep
  `CFL ≤ 0.4`; a larger value aborts at step 0 with an advective CFL violation.
- **`LX_D` / `LY_D`** trade cells against confinement: shrinking them cuts cost, but too small a
  `LY_D` raises `St` and `C_d`; the domain study above lists the amounts.
- **`MERGE=0.5`** improves the cut-cell conditioning, so each CG solve converges in fewer iterations.

The **staircase** shedding threshold is **~24 cells/D**: at `CELLS_PER_D` = 12 and 16 the staircase
wake stays steady (the perturbation decays), while 24/D develops a marginal von-Kármán street. A first
staircase shedding run:

```text
STAIRCASE=1 CELLS_PER_D=24 LX_D=16 LY_D=12 STEPS=3500 CFL=0.4 CG_TOL=1e-6 \
  cargo run --release -p deep_causality_cfd --example dec_cylinder_verification > re100_24_staircase.csv
```

### Aperture-resolved 

The aperture-resolved no-slip sheds at a **lower** resolution than the staircase: it places the wall
at the true surface and sharpens separation. The gate is a sustained street at **16 cells/D**,
where the staircase stays steady. Run the pair at the same grid and compare `v_probe` (the aperture-resolved one is the default; no flag):

```text
# Aperture-resolved (default) at the target threshold:
CELLS_PER_D=16 LX_D=16 LY_D=16 STEPS=4000 CFL=0.4 CG_TOL=1e-6 \
  cargo run --release -p deep_causality_cfd --example dec_cylinder_verification > re100_16_resolved.csv

# Staircase at the same grid (should stay steady):
STAIRCASE=1 CELLS_PER_D=16 LX_D=16 LY_D=16 STEPS=4000 CFL=0.4 CG_TOL=1e-6 \
  cargo run --release -p deep_causality_cfd --example dec_cylinder_verification > re100_16_staircase.csv
```

**Recorded pair (June 2026), superseded.** `re100_16_resolved.*` and `re100_16_staircase.*` hold this
pair as an earlier revision computed it, with other no-slip rows and with friction read from one
velocity sample per cut face. Their `St`, `C_d` and split are not results of the current code; the
domain and grid study above holds the current values. The pair still documents the threshold: the
aperture-resolved body sheds a sustained street at 16 cells/D, the staircase body decays to a steady
wake, and the `St` printed for the staircase is the crossing detector on numerical noise.

A defensible accuracy claim needs a **grid-convergence study** (16→24→32/D, Richardson-extrapolated)
plus `C_L,rms` / `θ_sep` / `C_pb`, sketched in `openspec/notes/archive/cfd/cfd-validation-plan.md`.

**Performance.** The aperture-resolved run is much slower than the staircase one, but the 16/D-vs-16/D
comparison is misleading: the staircase reaches a *steady* state and then coasts (its warm-started CG
converges in ~1 iteration once the field stops changing), whereas the aperture-resolved run *sheds*
and does a full projection solve every step. The fair speed comparison is against the
staircase at 24/D (the only staircase that sheds). Practical levers: the flow is **developed by
`t ≈ 30` (step ~1200)**, so `STEPS` can drop from 4000 to ~1600 (a few clean cycles) for a ~2.5× cut
with no accuracy loss. The per-stage projection **warm-starts both the φ potential and the λ
(cut-face multiplier) block** from the previous step, so in a developed limit cycle (both vary slowly)
the coupled CG converges in fewer iterations; the marched result is unchanged (warm tracks cold to
`< 1e-8`).

```text
# Reference-quality Re=100 (resolves the boundary layer; long, so run it in a pinned terminal):
CELLS_PER_D=32 LX_D=24 LY_D=12 STEPS=12000 \
  cargo run --release -p deep_causality_cfd --example dec_cylinder_verification > re100.csv

# Re-ladder rung, e.g. Re=200:
RE_D=200 CELLS_PER_D=32 LX_D=24 LY_D=12 STEPS=12000 \
  cargo run --release -p deep_causality_cfd --example dec_cylinder_verification > re200.csv
```

## A note on Resolution

The march is stable and **interior-divergence-free to the projection tolerance** at every resolution
(the global residual is the open-boundary inlet flux). Shedding is resolution-gated, with a measured
threshold: at `CELLS_PER_D` = 12 and
16 the **staircase** `Re=100` wake stays **steady** (the boundary layer, thickness `~D/√Re ≈ 0.1 D`,
is ~1–2 cells: under-resolved, so the discrete scheme is effectively sub-critical and the trigger's
perturbation decays), while at **24 cells/D a marginal von-Kármán street develops** (early transient
`St ≈ 0.21`). A domain-width experiment (24/D at `LY_D=8` vs a wider domain) moved `St` only from
~0.21 to ~0.22 for the staircase body. The **aperture-resolved no-slip** (the default here) places the
wall at the true surface and sheds a sustained limit cycle from 8 cells/D on. Warm-starting both the φ
and λ blocks offsets the per-step cost of the weighted projection, and trimming `STEPS` to the developed
window cuts wall-clock time.

## A note on `--features parallel`

The `parallel` feature rayon-parallelises the DEC **operator loops** (de Rham, sharp, wedge, interior
product). It does not touch the CG projection solves, which dominate the per-step cost here. On small
and medium grids it slows the run down, because the threads oversubscribe on short loops. It
helps only on large grids where the operator loops are substantial. Prefer the default serial build
unless you are running a large `CELLS_PER_D` and have measured a speedup.
