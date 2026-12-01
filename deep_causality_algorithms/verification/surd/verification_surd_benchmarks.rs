/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Reproduces the published results of the two validation systems of Martínez-Sánchez &
//! Lozano-Durán, "Observational causality by states and interaction type for scientific
//! discovery": the source-dependent and the target-dependent benchmark.
//!
//! Each system is three signals `q1, q2, q3`. For every signal the harness simulates the system,
//! bins the pairs `(q_i(n+1); q1(n), q2(n), q3(n))` into a joint histogram, runs `surd_states`,
//! and compares the normalized redundant, unique and synergistic causalities and the information
//! leak with the values the authors' notebooks print (`examples/E01_benchmark_source.ipynb` and
//! `examples/E02_benchmark_target.ipynb` in <https://github.com/ALD-Lab/SURD-states>, commit
//! `7f66f5f`). The systems, the sample count, the bin count and the bin edges are theirs. The
//! notebooks' stored outputs come from 5·10⁴ time steps.
//!
//! The random stream is not theirs: the notebooks draw from NumPy's generator and this harness
//! from `Xoshiro256`. The comparison therefore carries a tolerance for sampling error, stated at
//! `TOLERANCE`. `verification_surd_reference` compares the port with the reference implementation
//! on identical tables, to rounding error.
//!
//! Run: `cargo run --release -p deep_causality_algorithms --example verification_surd_benchmarks`
//!
//! Two optional arguments set the number of time steps (default `50000`, the published run) and
//! the seed (default `10`). The published values depend on the number of steps, because 4·10⁴
//! samples fill a 51⁴ histogram sparsely; with any other step count the harness prints the
//! comparison without judging it.

mod common;

use common::Report;
use deep_causality_algorithms::surd::{MaxOrder, SurdResult, surd_states};
use deep_causality_rand::{Distribution, Xoshiro256};
use deep_causality_stats::Normal;
use deep_causality_tensor::CausalTensor;

/// Time steps of the published runs.
const PUBLISHED_STEPS: usize = 50_000;
/// Leading samples the notebooks drop as transient.
const TRANSIENT: usize = 10_000;
/// Bins per variable in the notebooks.
const N_BINS: usize = 51;
/// Signals per system.
const N_VARS: usize = 3;
/// Largest accepted difference between a normalized causality (or the leak, as a fraction) and
/// its published value. The published values carry four decimals; the rest is sampling error of
/// an independent random stream over 5·10⁷ steps.
const TOLERANCE: f64 = 0.02;

/// The published output for one target signal: normalized causalities in the order
/// `R12, R13, R23, R123, U1, U2, U3, S12, S13, S23, S123`, then the information leak in percent.
struct Published {
    causalities: [f64; 11],
    leak_percent: f64,
}

/// Keys of the eleven causalities, in the order of `Published::causalities`. The first seven are
/// read from `redundant_info`, the last four from `synergistic_info`.
const KEYS: [(&str, &[usize]); 11] = [
    ("R12", &[1, 2]),
    ("R13", &[1, 3]),
    ("R23", &[2, 3]),
    ("R123", &[1, 2, 3]),
    ("U1", &[1]),
    ("U2", &[2]),
    ("U3", &[3]),
    ("S12", &[1, 2]),
    ("S13", &[1, 3]),
    ("S23", &[2, 3]),
    ("S123", &[1, 2, 3]),
];

/// `examples/E01_benchmark_source.ipynb`, signals 1 to 3.
const PUBLISHED_SOURCE: [Published; N_VARS] = [
    Published {
        causalities: [
            0.0006, 0.0021, 0.0000, 0.0072, 0.0076, 0.0000, 0.0000, 0.0879, 0.0308, 0.0990, 0.7646,
        ],
        leak_percent: 52.04,
    },
    Published {
        causalities: [
            0.1529, 0.0001, 0.0000, 0.0081, 0.2486, 0.0777, 0.0000, 0.2645, 0.0429, 0.0092, 0.1960,
        ],
        leak_percent: 35.48,
    },
    Published {
        causalities: [
            0.0000, 0.1666, 0.0000, 0.0070, 0.2299, 0.0000, 0.0379, 0.0536, 0.3043, 0.0051, 0.1956,
        ],
        leak_percent: 36.23,
    },
];

/// `examples/E02_benchmark_target.ipynb`, signals 1 to 3.
const PUBLISHED_TARGET: [Published; N_VARS] = [
    Published {
        causalities: [
            0.0001, 0.0049, 0.0001, 0.0089, 0.0020, 0.0000, 0.0013, 0.0623, 0.0348, 0.1416, 0.7438,
        ],
        leak_percent: 47.16,
    },
    Published {
        causalities: [
            0.0978, 0.0000, 0.0000, 0.0129, 0.3776, 0.0423, 0.0000, 0.1906, 0.0646, 0.0066, 0.2076,
        ],
        leak_percent: 30.99,
    },
    Published {
        causalities: [
            0.0000, 0.1541, 0.0000, 0.0184, 0.1034, 0.0000, 0.2254, 0.0487, 0.2163, 0.0260, 0.2077,
        ],
        leak_percent: 31.93,
    },
];

/// One step of the source-dependent system (`analytic_eqs.source` in the reference repository):
/// `q1` drives `q2` when `q1 > 0` and `q3` when `q1 < 0`; otherwise each relaxes on its own past.
fn step_source(q: [f64; N_VARS], w: [f64; N_VARS]) -> [f64; N_VARS] {
    let q2 = if q[0] > 0.0 {
        q[0].sin() + 0.1 * w[1]
    } else {
        0.9 * q[1] + 0.1 * w[1]
    };
    let q3 = if q[0] < 0.0 {
        q[0].cos() + 0.1 * w[2]
    } else {
        0.9 * q[2] + 0.1 * w[2]
    };
    [w[0], q2, q3]
}

/// One step of the target-dependent system (`analytic_eqs.target`): `q1` drives `q2` when the
/// driven value is positive and `q3` when it is negative; otherwise each follows its own past.
fn step_target(q: [f64; N_VARS], w: [f64; N_VARS]) -> [f64; N_VARS] {
    let driven_2 = q[0] * q[0].sin() + 0.1 * w[1];
    let q2 = if driven_2 > 0.0 {
        driven_2
    } else {
        q[1] + 0.1 * w[1]
    };
    let driven_3 = q[0] * q[0].cos() + 0.1 * w[2];
    let q3 = if driven_3 < 0.0 {
        driven_3
    } else {
        q[2] + 0.1 * w[2]
    };
    [w[0], q2, q3]
}

/// Runs `visit(previous, next)` over every retained consecutive pair of the simulated signal.
///
/// The noise terms follow the reference: `W1 ~ N(0, 1)`, `W2 ~ N(-2, 1)`, `W3 ~ N(2, 1)`. The
/// same seed yields the same signal, so two calls visit identical pairs.
fn simulate(
    step: fn([f64; N_VARS], [f64; N_VARS]) -> [f64; N_VARS],
    n_steps: usize,
    seed: u64,
    mut visit: impl FnMut(&[f64; N_VARS], &[f64; N_VARS]),
) -> Result<(), Box<dyn std::error::Error>> {
    let mut rng = Xoshiro256::from_seed(seed);
    let noise = [
        Normal::new(0.0_f64, 1.0)?,
        Normal::new(-2.0_f64, 1.0)?,
        Normal::new(2.0_f64, 1.0)?,
    ];
    let mut q = [0.0_f64; N_VARS];
    for n in 0..n_steps - 1 {
        let w = [
            noise[0].sample(&mut rng),
            noise[1].sample(&mut rng),
            noise[2].sample(&mut rng),
        ];
        let next = step(q, w);
        // The notebooks keep the last `n_steps - TRANSIENT` samples and pair sample n with n+1.
        if n >= TRANSIENT {
            visit(&q, &next);
        }
        q = next;
    }
    Ok(())
}

/// The notebooks' half-range of the bins: the 99.99th percentile of all samples, rounded down.
///
/// A percentile needs the sorted samples; its integer part only needs counts. The percentile is
/// at least `m` exactly when at least 0.01 % of the samples are `>= m`.
fn bin_half_range(
    step: fn([f64; N_VARS], [f64; N_VARS]) -> [f64; N_VARS],
    n_steps: usize,
    seed: u64,
) -> Result<f64, Box<dyn std::error::Error>> {
    const MAX_HALF_RANGE: usize = 64;
    let mut at_least = [0u64; MAX_HALF_RANGE];
    let mut samples = 0u64;
    simulate(step, n_steps, seed, |q, _| {
        for &value in q {
            samples += 1;
            if value >= 1.0 {
                let top = (value.floor() as usize).min(MAX_HALF_RANGE - 1);
                for count in &mut at_least[1..=top] {
                    *count += 1;
                }
            }
        }
    })?;
    let threshold = (samples as f64 * 1e-4) as u64;
    let half_range = (1..MAX_HALF_RANGE)
        .rev()
        .find(|&m| at_least[m] >= threshold)
        .ok_or("the 99.99th percentile of the samples is below 1")?;
    Ok(half_range as f64)
}

/// Joint histograms of `(q_i(n+1); q1(n), q2(n), q3(n))` for `i = 1, 2, 3`, each of shape
/// `[N_BINS; 4]` with the target on axis 0.
///
/// The edges are the notebooks': `N_BINS` bins of width `2·half_range / (N_BINS - 1)` starting at
/// `-half_range`. A pair with any coordinate outside the edges is dropped, as `numpy.histogramdd`
/// drops it.
fn histograms(
    step: fn([f64; N_VARS], [f64; N_VARS]) -> [f64; N_VARS],
    n_steps: usize,
    seed: u64,
    half_range: f64,
) -> Result<Vec<Vec<f64>>, Box<dyn std::error::Error>> {
    let bin_width = 2.0 * half_range / (N_BINS - 1) as f64;
    let bin = |value: f64| -> Option<usize> {
        let position = (value + half_range) / bin_width;
        if position < 0.0 {
            return None;
        }
        let index = position as usize;
        // The last edge is inclusive.
        if index < N_BINS {
            Some(index)
        } else if position == N_BINS as f64 {
            Some(N_BINS - 1)
        } else {
            None
        }
    };

    let cells = N_BINS.pow(4);
    let mut hists = vec![vec![0.0_f64; cells]; N_VARS];
    simulate(step, n_steps, seed, |q, next| {
        if let (Some(b1), Some(b2), Some(b3)) = (bin(q[0]), bin(q[1]), bin(q[2])) {
            let source_cell = (b1 * N_BINS + b2) * N_BINS + b3;
            for (hist, &target) in hists.iter_mut().zip(next) {
                if let Some(bt) = bin(target) {
                    hist[bt * N_BINS.pow(3) + source_cell] += 1.0;
                }
            }
        }
    })?;
    Ok(hists)
}

/// The eleven causalities normalized by the largest mutual information, as the notebooks print
/// them, followed by the information leak in percent.
fn normalized(result: &SurdResult<f64>) -> ([f64; 11], f64) {
    let scale = result
        .mutual_info()
        .values()
        .copied()
        .fold(f64::MIN, f64::max);
    let mut out = [0.0; 11];
    for (slot, (index, (_, key))) in out.iter_mut().zip(KEYS.iter().enumerate()) {
        let map = if index < 7 {
            result.redundant_info()
        } else {
            result.synergistic_info()
        };
        *slot = map.get(*key).copied().unwrap_or(0.0) / scale;
    }
    (out, 100.0 * result.info_leak())
}

fn verify_system(
    report: &mut Report,
    name: &str,
    step: fn([f64; N_VARS], [f64; N_VARS]) -> [f64; N_VARS],
    published: &[Published; N_VARS],
    n_steps: usize,
    seed: u64,
) -> Result<(), Box<dyn std::error::Error>> {
    let half_range = bin_half_range(step, n_steps, seed)?;
    println!("\n{name}: {n_steps} steps, {N_BINS} bins on [-{half_range}, {half_range}]");
    let hists = histograms(step, n_steps, seed, half_range)?;
    let judge = n_steps == PUBLISHED_STEPS;

    for (signal, (hist, reference)) in hists.into_iter().zip(published).enumerate() {
        let p = CausalTensor::new(hist, vec![N_BINS; N_VARS + 1])?;
        let result = surd_states(&p, MaxOrder::Max)?;
        let (values, leak_percent) = normalized(&result);

        println!(
            "  signal {}            port   published      diff",
            signal + 1
        );
        let mut worst = 0.0_f64;
        for ((label, _), (&value, &expected)) in
            KEYS.iter().zip(values.iter().zip(&reference.causalities))
        {
            let diff = value - expected;
            worst = worst.max(diff.abs());
            println!("    {label:<5}        {value:>8.4}    {expected:>8.4}  {diff:>+8.4}");
        }
        let leak_diff = leak_percent - reference.leak_percent;
        worst = worst.max(leak_diff.abs() / 100.0);
        println!(
            "    leak %       {leak_percent:>8.2}    {:>8.2}  {leak_diff:>+8.2}",
            reference.leak_percent
        );
        if judge {
            report.check(
                &format!(
                    "{name}, signal {}: all twelve published values within {TOLERANCE} \
                     (largest difference {worst:.4})",
                    signal + 1
                ),
                worst < TOLERANCE,
            );
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let n_steps = match std::env::args().nth(1) {
        Some(arg) => arg.parse::<usize>()?,
        None => PUBLISHED_STEPS,
    };
    let seed = match std::env::args().nth(2) {
        Some(arg) => arg.parse::<u64>()?,
        None => 10,
    };
    if n_steps <= TRANSIENT + 1 {
        return Err(format!("need more than {} time steps", TRANSIENT + 1).into());
    }

    let mut report = Report::new("published benchmark results (SURD-states, Figs. 2 and 3)");
    if n_steps != PUBLISHED_STEPS {
        println!(
            "  {n_steps} steps instead of the published {PUBLISHED_STEPS}: values are printed, \
             not judged"
        );
    }

    verify_system(
        &mut report,
        "source-dependent benchmark",
        step_source,
        &PUBLISHED_SOURCE,
        n_steps,
        seed,
    )?;
    verify_system(
        &mut report,
        "target-dependent benchmark",
        step_target,
        &PUBLISHED_TARGET,
        n_steps,
        seed,
    )?;

    report.finish();
    Ok(())
}
