<!--
SPDX-License-Identifier: MIT
Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
-->

# `deep_causality_cfd/papers/`

Load-bearing constants, kernels, and validation references cite their source by author-year in the
docstring or harness that uses them; the source PDF lives here. This index maps each PDF to the code
that cites it, so an uncited PDF shows up.

## Present and cited

| PDF | Reference | Cited by |
|-----|-----------|----------|
| `kirkpatrick2003.pdf` | Kirkpatrick et al. (2003) | `src/solvers/dec/surface_force.rs` |
| `Droege2005.pdf` | Dröge & Verstappen (2005) | `verification/dec_cylinder_verification/` (St and C_d reference bands) |
| `mohamed2016.pdf` | Mohamed, Hirani & Samtaney (2016), "Discrete exterior calculus discretization of incompressible Navier–Stokes equations over surface simplicial meshes", J. Comput. Phys. 312:175–191 | `src/solvers/dec/mod.rs` (the DEC NS formulation this solver follows, on a periodic lattice complex rather than a surface simplicial mesh) |
| `mittal2005.pdf` | Mittal & Iaccarino (2005), "Immersed Boundary Methods", Annu. Rev. Fluid Mech. 37:239–261 | `src/solvers/qtt/immersed_2d.rs` (the immersed-boundary method class the Brinkman penalization belongs to); `cut_face_constraints` in `deep_causality_topology` (the wall condition by interpolation at the surface) |

## Cited in code, PDF not yet present

Add these PDFs to complete the convention. The bibliographic details below are what the citing code
states; confirm each against the published record when adding the file.

- **Angot, Bruneau & Fabrie (1999)**, "A penalization method to take into account obstacles in
  incompressible viscous flows", Numerische Mathematik 81(4):497–520. Cited by
  `src/solvers/qtt/immersed_2d.rs` and `verification/qtt_cylinder_verification/` for the Brinkman
  penalization method and its `η → 0` convergence rate (`O(η^{3/4})`).
- **Peddinti et al. (2024)**, "Quantum-inspired framework for computational fluid dynamics",
  Communications Physics 7, 135. Cited by `src/tensor_bridge/mod.rs` and the QTT verification
  READMEs as the MPS Navier–Stokes construction the bridge follows.
- **Kazeev & Khoromskij (2012)**, "Low-Rank Explicit QTT Representation of the Laplace Operator and Its
  Inverse", SIAM Journal on Matrix Analysis and Applications 33(3), 742–758, doi:10.1137/100820479.
  Cited by `src/tensor_bridge/mod.rs` for the QTT finite-difference operator construction.
- **Lai & Peskin (2000)**, "An Immersed Boundary Method with Formal Second-Order Accuracy and Reduced
  Numerical Viscosity", Journal of Computational Physics 160:705–719. Cited by
  `src/solvers/dec/dec_ns_solver/body_force.rs` for the drag as the reversed boundary force.

Other references cited in prose without a PDF here (Park, RAM-C II, Millikan–White, Ghia 1982,
Taylor & Green 1937, Sod 1978, Gourianov et al. 2022) are named at their use sites with enough
detail to locate them. The crate README's `papers/` row points at this index and does not claim
that every cited source is present.
