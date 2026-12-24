/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

#[cfg(test)]
mod adjunction_tests;
#[cfg(all(test, feature = "alloc"))]
mod applicative_tests;
#[cfg(all(test, feature = "alloc"))]
mod arrow_interpreter_tests;
#[cfg(test)]
mod arrow_tests;
#[cfg(test)]
mod bifunctor_tests;
#[cfg(all(test, feature = "alloc"))]
mod comonad_tests;
#[cfg(test)]
mod cybernetic_loop_tests;
// `Free`/`Cofree` are alloc-only; gate like `formalization_lean/free_monad_tests`.
#[cfg(all(test, feature = "alloc"))]
mod clone_functor_tests;
#[cfg(test)]
mod endomorphism_tests;
// `Free`/`Cofree` are alloc-only; gate like `formalization_lean/free_monad_tests`.
#[cfg(all(test, feature = "alloc"))]
mod eq_debug_functor_tests;
#[cfg(all(test, feature = "alloc"))]
mod foldable_tests;
#[cfg(all(test, feature = "alloc"))]
mod functor_tests;
#[cfg(test)]
mod io_tests;
#[cfg(all(test, feature = "alloc"))]
mod monad_tests;
#[cfg(test)]
mod monoidal_merge_tests;
#[cfg(test)]
mod morphism_tests;
#[cfg(all(test, feature = "alloc"))]
mod natural_transformation_tests;
#[cfg(test)]
mod parametric_monad_tests;
#[cfg(test)]
mod profunctor_tests;
#[cfg(all(test, feature = "alloc"))]
mod pure_tests;
#[cfg(test)]
mod riemann_map_tests;
#[cfg(all(test, feature = "alloc"))]
mod traversable_tests;
