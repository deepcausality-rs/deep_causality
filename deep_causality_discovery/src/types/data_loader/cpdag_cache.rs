/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Keyed "learn-once, rank-many" CPDAG cache for the BRCD sub-pipeline.
//!
//! When no CPDAG is supplied, learning the structure with BOSS is the expensive
//! step and depends only on the observational (normal) data plus the BOSS seed.
//! This module persists the learned CPDAG keyed to that input, so a later run on
//! identical data/seed loads the cached graph and skips structure learning.
//!
//! ## Correctness, not convenience
//! A saved CPDAG is valid only for the same normal dataset and the same BOSS
//! configuration. Because the learn step always uses
//! [`BossConfig::with_seed(seed)`], fixing the seed implicitly fixes the entire
//! BOSS config (the two numeric knobs `ε`/`λ` are pinned to the reference). The
//! cache key therefore hashes the normal tensor values, its shape, the seed, and a
//! [`CACHE_FORMAT_VERSION`] tag that is bumped whenever a learner change would
//! alter the CPDAG produced for the same data/seed.
//!
//! The key is stored out-of-band in a sidecar file `"<cache_path>.key"` so the
//! CSV stays round-trippable through the unchanged
//! [`load_cpdag_csv`]/[`save_cpdag_csv`]. On load the key is recomputed from the
//! current data + seed and compared to the sidecar; only an exact match is a hit.
//! Any mismatch, missing sidecar, or unreadable cache degrades to re-learning and
//! overwrites both the CSV and the sidecar — a stale cache never silently yields a
//! wrong graph.
//!
//! A run locks the sidecar until it has loaded or stored the graph, so runs that share a
//! cache path follow each other and a key always belongs to the graph next to it.

use crate::types::data_loader::cpdag_csv::{load_cpdag_csv, save_cpdag_csv};
use crate::{BrcdLoadError, Precision};
use deep_causality_algorithms::brcd::{BossConfig, boss_learn};
use deep_causality_num::ToPrimitive;
use deep_causality_tensor::CausalTensor;
use deep_causality_topology::MixedGraph;
use std::fs::File;
use std::io::{Read, Seek, Write};

/// FNV-1a offset basis (64-bit).
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
/// FNV-1a prime (64-bit).
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// Learner/format version tag folded into every cache key.
///
/// The key authenticates the *inputs* (normal data + seed) but not the *learner*
/// itself. Bump this whenever a change alters the CPDAG that BOSS produces for the
/// same `(data, seed)` — a scoring fix, or a change to the pinned `ε`/`λ` defaults
/// — so that caches written by an older learner are treated as a miss and
/// re-learned rather than silently trusted.
const CACHE_FORMAT_VERSION: u64 = 2;

/// Computes a deterministic, dependency-free FNV-1a hash over the normal tensor
/// values, its shape, and the BOSS seed.
///
/// Each value is normalized through `to_f64().to_bits()` so the key is stable
/// across precisions that represent the same numbers, and the shape dims and seed
/// are folded in so a reshape or a seed change invalidates the cache.
pub(crate) fn cache_key<T: ToPrimitive>(normal: &CausalTensor<T>, seed: u64) -> u64 {
    let mut hash = FNV_OFFSET;
    let mut fold = |bytes: [u8; 8]| {
        for b in bytes {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
    };

    // Learner/format version first, so a learner change invalidates older caches
    // regardless of data/seed.
    fold(CACHE_FORMAT_VERSION.to_le_bytes());

    // Shape dims first (length, then each dim) so two tensors with the same flat
    // values but different shapes hash differently.
    fold((normal.shape().len() as u64).to_le_bytes());
    for &dim in normal.shape() {
        fold((dim as u64).to_le_bytes());
    }

    // Values, normalized to f64 bit patterns. A non-finite or non-convertible
    // value folds in a fixed sentinel so the hash stays total and deterministic.
    for value in normal.as_slice() {
        let bits = value.to_f64().map(f64::to_bits).unwrap_or(u64::MAX);
        fold(bits.to_le_bytes());
    }

    // Seed last; this also implicitly fixes the BOSS config (see module docs).
    fold(seed.to_le_bytes());

    hash
}

/// The sidecar path holding the cache key for a given CPDAG cache CSV.
fn sidecar_path(cache_path: &str) -> String {
    format!("{cache_path}.key")
}

/// Opens the sidecar, creating it if it is missing, and locks it until the handle is dropped.
/// A sidecar without write permission opens for reading with a shared lock, so that a read-only
/// cache can be hit.
fn lock_sidecar(cache_path: &str) -> std::io::Result<File> {
    let path = sidecar_path(cache_path);
    let writable = File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path);
    match writable {
        Ok(sidecar) => {
            sidecar.lock()?;
            Ok(sidecar)
        }
        Err(_) => {
            let sidecar = File::open(&path)?;
            sidecar.lock_shared()?;
            Ok(sidecar)
        }
    }
}

/// Reads the stored key, returning `None` if it is missing or unparseable (treated as a cache
/// miss, never a hard failure).
fn read_key(sidecar: &mut File) -> Option<u64> {
    let mut raw = String::new();
    sidecar.read_to_string(&mut raw).ok()?;
    u64::from_str_radix(raw.trim(), 16).ok()
}

/// Replaces the content of the sidecar by the key as lowercase hex.
fn write_key(sidecar: &mut File, key: u64) -> std::io::Result<()> {
    sidecar.set_len(0)?;
    sidecar.rewind()?;
    sidecar.write_all(format!("{key:016x}").as_bytes())
}

fn sidecar_error(error: std::io::Error) -> BrcdLoadError {
    BrcdLoadError::Learning(format!("failed to access the cache key sidecar: {error}"))
}

/// Resolves the CPDAG from a keyed cache, learning + persisting on a miss.
///
/// Order of operations:
/// 1. compute `key` from `normal` + `seed`, then open and lock the sidecar;
/// 2. if the cache CSV exists and the stored key equals the recomputed key, load and return the cached graph (hit, skips BOSS);
/// 3. otherwise run `boss_learn` on `normal` with `BossConfig::with_seed(seed)`
///    (matching `brcd_run(None)` exactly so warm == cold), persist the learned
///    graph to the cache CSV and write the key sidecar, and return it.
///
/// A read/parse failure of either the cache CSV or the sidecar degrades to
/// re-learning rather than failing.
///
/// # Errors
/// * [`BrcdLoadError::Learning`] if BOSS learning fails, or opening, locking or writing
///   the sidecar.
/// * [`BrcdLoadError::Cpdag`] if saving the learned graph as CSV fails.
pub(crate) fn resolve_cached_cpdag<T>(
    normal: &CausalTensor<T>,
    cache_path: &str,
    seed: u64,
) -> Result<MixedGraph<()>, BrcdLoadError>
where
    T: Precision,
{
    let key = cache_key(normal, seed);

    // Held until this function returns; another run on the same cache path waits here.
    let mut sidecar = lock_sidecar(cache_path).map_err(sidecar_error)?;

    // Cache hit: CSV present, the stored key matches, and the CSV parses. An unreadable / corrupt CSV simply fails the `let Ok(..)` and falls
    // through to re-learning below.
    if std::path::Path::new(cache_path).exists()
        && read_key(&mut sidecar) == Some(key)
        && let Ok(graph) = load_cpdag_csv(cache_path)
    {
        return Ok(graph);
    }

    // Cache miss or stale: re-learn, then overwrite the cache CSV and sidecar.
    let config = BossConfig::<T>::with_seed(seed);
    let learned = boss_learn(normal, &config)
        .map_err(|e| BrcdLoadError::Learning(format!("BOSS structure learning failed: {e}")))?;

    // The old key is cleared first: if a later write fails, no stored key vouches for a
    // graph that was learned from other data.
    sidecar.set_len(0).map_err(sidecar_error)?;
    save_cpdag_csv(&learned, cache_path)?;
    write_key(&mut sidecar, key).map_err(sidecar_error)?;

    Ok(learned)
}

#[cfg(test)]
mod tests {
    use super::cache_key;
    use deep_causality_tensor::CausalTensor;

    fn key(values: [f64; 4], shape: [usize; 2], seed: u64) -> u64 {
        cache_key(
            &CausalTensor::new(values.to_vec(), shape.to_vec()).unwrap(),
            seed,
        )
    }

    #[test]
    fn test_cache_key_matches_an_independent_fnv1a() {
        // FNV-1a over the little-endian words 2, 2, 2, 2, the four doubles and 7, computed with
        // a separate Python implementation.
        let base = key([1.0, -2.5, 0.0, 3.0], [2, 2], 7);
        assert_eq!(base, 0x9194_ef46_ff39_63f3);
    }

    #[test]
    fn test_cache_key_depends_on_values_shape_and_seed_but_not_on_precision() {
        let values = [1.0, -2.5, 0.0, 3.0];
        let base = key(values, [2, 2], 7);
        assert_ne!(base, key([1.0, -2.5, 0.0, 3.5], [2, 2], 7));
        assert_ne!(base, key(values, [4, 1], 7));
        assert_ne!(base, key(values, [2, 2], 8));
        let single = CausalTensor::new(values.map(|v| v as f32).to_vec(), vec![2, 2]).unwrap();
        assert_eq!(base, cache_key(&single, 7));
    }
}
