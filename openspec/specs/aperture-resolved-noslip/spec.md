# aperture-resolved-noslip Specification

## Purpose

Impose the immersed-body no-slip at the **wetted cut-face** of each `Cut` cell (a smooth,
aperture-resolved wall) instead of the binary staircase of solid-incident edges, so the discrete body
follows the immersed surface continuously. This sharpens separation, lowers the cylinder shedding
threshold (~24 cells/D → ~16 cells/D), and moves Strouhal/drag toward reference — serving the
"reference-quality `Re=100` validation in minutes, not hours" goal. Created by archiving change
`add-aperture-resolved-noslip`.

## Requirements

### Requirement: Cut-face no-slip derivation

The system SHALL derive the immersed no-slip / no-penetration constraint of a `Cut` cell from that
cell's cut-geometry — its `CutFaceFragment`s (each carrying a `(D−1)`-area and an outward unit
normal) and their centroids — rather than from the binary "edge incident to a `Solid` cell"
test. The derived constraint SHALL represent the wall condition at the wetted sub-cell surface, so
that the discrete body follows the immersed surface continuously rather than as an axis-aligned
stair-step.

#### Scenario: A cut cell constrains from its fragment, not its whole edge ring

- **WHEN** a registry contains a `Cut` cell with a non-empty fragment set
- **THEN** the immersed constraint derived for that cell is a function of the fragment areas,
  outward normals and centroids, and of the sides of the cell
- **AND** it is not the unconditional zeroing of every edge incident to the cell

#### Scenario: Fully-fluid and fully-solid cells are unaffected by the cut-face path

- **WHEN** a cell is full `Fluid` (every aperture 1, no fragments) or full `Solid` (every aperture 0)
- **THEN** the cut-face derivation contributes no partial constraint for that cell
- **AND** a full `Solid` cell still pins its interior to zero (no flow inside the body)

### Requirement: Cut-face rows read the velocity at the surface

Each cut-face row SHALL evaluate one component of the velocity at the area-weighted centroid of the cell's fragments, from the edges of that cell alone.

The edge unknowns are line integrals over the edges; the row coefficients are interpolation weights.
The component along each axis is interpolated multilinearly across the other axes and carried along
its own axis from the middle of the edges to the centroid, with the derivative that the no-slip
condition and the circulation of the cell determine. A cell whose fragments face each other has no
common wall normal and uses the interpolation alone. The row holds the mean of the fragments of a
cell at rest, not each fragment: a cell with several separate walls is under-resolved. The apertures
SHALL NOT enter the weights. A fragment whose centroid lies outside its cell SHALL be refused with
an error.

#### Scenario: A planar wall holds a linear shear at rest

- **WHEN** a planar wall `n·x = d` of any inclination and offset cuts a cell of a uniform, per-axis or
  graded lattice, and the edges carry the exact line integrals of `u = (n·x − d) a` with `a ⊥ n`
- **THEN** every row of the cell evaluates to zero, to the rounding of the scalar type

#### Scenario: A constant velocity is read as it is

- **WHEN** the edges of a cut cell with equal sides carry a constant velocity
- **THEN** the weights along each axis sum to that axis' component of the row's direction

#### Scenario: A centroid outside its cell is refused

- **WHEN** a registry holds a fragment whose centroid lies outside its cell by more than rounding
- **THEN** the derivation returns an error and no rows

### Requirement: No-penetration and no-slip at the wetted surface

The constrained velocity field SHALL satisfy **tangential no-slip** (zero tangential velocity relative
to a static body, or the prescribed wall velocity for a moving body) at the wetted cut face as an
explicit constraint, expressed in the local wall frame from the fragment's stored outward unit normal,
to an accuracy that improves with cut-cell resolution. **No-penetration** (zero net flux normal to the
immersed surface) SHALL hold in aggregate, carried by the body-interior zero pins together with the
projection's divergence-freeness (so the net flux through the body surface vanishes by discrete
divergence), rather than as an explicit per-fragment constraint row. (Rationale: a closed body's
per-fragment no-penetration rows are linearly dependent — the discrete `∮ n·u = 0` identity — and
redundant given the interior pins, so enforcing them explicitly is ill-conditioned and unnecessary.)

#### Scenario: A static immersed body enforces tangential no-slip and aggregate no-penetration

- **WHEN** the solver marches a flow past a static aperture-resolved immersed body
- **THEN** the tangential velocity reconstructed at the wetted cut face is zero (no-slip) within the
  projection's solve tolerance
- **AND** the net volumetric flux through the body surface is zero (aggregate no-penetration), the
  body interior staying at rest while the interior divergence holds at the solve tolerance

### Requirement: Reduction to the staircase set on axis-aligned solid layers

The aperture-resolved constraint SHALL reduce to the existing staircase (wall-tangential) edge set on
an immersed body modelled as `Solid` cells coincident with an axis-aligned wall (apertures 0 or 1,
axis-aligned fragments), so that the axis-aligned no-slip results do not move.

#### Scenario: Axis-aligned solid layer matches the wall solver

- **WHEN** an immersed `Solid` cell layer is placed coincident with a vertex-collocated no-slip wall
- **THEN** the aperture-resolved constraint set equals the staircase `solid_incident_edges` set for
  that configuration
- **AND** the marched steady state reproduces the analytic wall profile (e.g. Poiseuille for the
  reduced channel height) to rounding, as the staircase path already does

### Requirement: Composition with the constrained projector and cut Hodge star

The aperture-resolved constraint SHALL be carried by **additive** weighted-constraint entry points on
the existing projectors (`leray_project_constrained_weighted_opts` / `leray_project_open_weighted_opts`)
that leave the existing `leray_project_constrained_opts` / `leray_project_open_opts` signatures and
behaviour unchanged (no API break; an empty constraint-row set delegates to the binary path
bit-identically). The cut Hodge star (`dual_fluid_fraction`) continues to carry the clipped volume /
dual fraction independently. The marched field SHALL remain divergence-free (interior) to the
projection tolerance with the aperture-resolved body in place, the same guarantee the staircase path
provides.

#### Scenario: Divergence-free march with an aperture-resolved body

- **WHEN** a flow is marched past an aperture-resolved immersed body through the existing solver
- **THEN** the interior divergence residual stays at the projection's solve tolerance every step
- **AND** the existing (binary) projector signatures are unchanged — the weighted path is additive and
  reduces to the binary path bit-identically when no aperture-resolved rows are present

### Requirement: Non-regression of non-immersed paths

The change SHALL NOT alter axis-aligned wall behavior or the fully-periodic path. An empty cut-cell
registry SHALL leave the march bit-identical to the Stage-3 result.

#### Scenario: Empty registry is bit-identical

- **WHEN** the solver runs with an empty `CutCellRegistry`
- **THEN** the marched state is bit-identical to the same run with no registry attached

#### Scenario: Periodic and wall-only paths are unchanged

- **WHEN** the lattice is fully periodic, or wall-bounded with no immersed body
- **THEN** the constrained-edge set and the marched result are unchanged from before this change

### Requirement: Aperture-resolved cylinder sheds at lower resolution, fast

With the aperture-resolved body, the isolated-cylinder validation SHALL develop a von-Kármán street at
a **lower resolution than the staircase** (which sheds only at ~24 cells/D, marginally), the target
being a sustained street at **~16 cells/D**, so a developed `Re=100` run reaches the measurement window
in **minutes** rather than hours. The Strouhal number SHALL be within a few percent of the reference
(`St(Re=100) ≈ 0.164–0.165`, Williamson; Dröge–Verstappen) and the recovered drag `C_d` SHALL move
toward the reference relative to the staircase — the matched symmetry-preserving cut-cell reference
(Dröge–Verstappen 2005) gives `C_d ≈ 1.24` (pressure ≈ 0.93 + friction ≈ 0.31; friction ≈ 25 %),
against an experimental `C_d ≈ 1.24–1.33`.

#### Scenario: Sheds at a coarser grid than the staircase

- **WHEN** the cylinder validation harness runs at `Re = 100` with the aperture-resolved body at a
  resolution where the staircase body does **not** shed (e.g. 16 cells/D)
- **THEN** the wake probe shows a sustained (non-decaying) shedding oscillation
- **AND** the estimated Strouhal number is within a few percent of `0.164`
- **AND** the same run with the staircase body at that resolution stays steady

### Requirement: One-sided wall-normal friction diagnostic

The `viscous_surface_force` friction-drag diagnostic SHALL evaluate the wall shear with a **one-sided
wall-normal gradient to the true surface distance** (`S_ij · N_j` with the fragment normal and the
perpendicular distance `Δh`), per Kirkpatrick et al. (2003), rather than the central difference it
currently uses. This is an independent, read-only refinement of the friction-`C_d` component and SHALL
NOT change the solver's no-slip mechanism.

#### Scenario: Friction drag uses the true wall distance

- **WHEN** the friction surface force is evaluated on a cut body
- **THEN** the wall shear is computed from the one-sided wall-normal gradient and the true distance
  `Δh`, not a central difference across the cell
- **AND** the change is confined to the diagnostic; the marched solver result is unchanged
