/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

use deep_causality_num_complex::Complex;
use deep_causality_stats::Xoshiro256;
use deep_causality_topology::GaugeGroup;
use deep_causality_topology::LatticeComplex;
use deep_causality_topology::LatticeGaugeField;
use deep_causality_topology::LinkVariable;
use deep_causality_topology::{LatticeCell, SU2, SU3};
use std::sync::Arc;

// Define a test gauge group (U1 is simplest for testing)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct U1;

impl GaugeGroup for U1 {
    const LIE_ALGEBRA_DIM: usize = 1;
    const IS_ABELIAN: bool = true;

    fn matrix_dim() -> usize {
        1
    }
    fn name() -> &'static str {
        "U1"
    }
}

#[test]
fn test_metropolis_sweep_empty_lattice() {
    let shape = [1];
    let lattice = Arc::new(LatticeComplex::new(shape, [false]));

    use std::collections::HashMap;
    let empty_links = HashMap::new();
    let mut field = LatticeGaugeField::<U1, 1, Complex<f64>, f64, ()>::from_links_unchecked(
        lattice,
        empty_links,
        1.0,
        (),
    );

    // Verify it is empty
    assert!(field.has_no_links());

    let mut rng = Xoshiro256::new();
    let acceptance = field.try_metropolis_sweep(0.1, &mut rng).unwrap();

    assert_eq!(acceptance, 0.0);
}

#[test]
fn test_metropolis_update_rejects_non_positive_epsilon() {
    use deep_causality_topology::TopologyErrorEnum;
    let shape = [2, 2];
    let lattice = Arc::new(LatticeComplex::new(shape, [true, true]));
    let mut field =
        LatticeGaugeField::<U1, 2, Complex<f64>, f64>::try_identity(lattice, 1.0).unwrap();
    let edge = field.link_cells()[0].clone();
    let mut rng = Xoshiro256::new();

    let err = field
        .try_metropolis_update(&edge, 0.0, &mut rng)
        .unwrap_err();
    match err.0 {
        TopologyErrorEnum::LatticeGaugeError(ref msg) => {
            assert!(msg.contains("Metropolis epsilon"));
        }
        ref other => panic!("Expected LatticeGaugeError, got {:?}", other),
    }

    let err_neg = field
        .try_metropolis_update(&edge, -0.1, &mut rng)
        .unwrap_err();
    match err_neg.0 {
        TopologyErrorEnum::LatticeGaugeError(_) => {}
        ref other => panic!("Expected LatticeGaugeError, got {:?}", other),
    }
}

#[test]
fn test_metropolis_sweep_empty_field_returns_zero_rate() {
    // Edge-case path through `if total == 0 { return Ok(0.0) }` in try_metropolis_sweep.
    use std::collections::HashMap;
    let lattice = Arc::new(LatticeComplex::<2, f64>::new([2, 2], [true, true]));
    let links: HashMap<_, LinkVariable<U1, Complex<f64>, f64>> = HashMap::new();
    let mut field: LatticeGaugeField<U1, 2, Complex<f64>, f64> =
        LatticeGaugeField::from_links_unchecked(lattice, links, 1.0, ());
    let mut rng = Xoshiro256::new();
    let rate = field.try_metropolis_sweep(0.1, &mut rng).unwrap();
    assert_eq!(rate, 0.0);
}

// ---------------------------------------------------------------------------------------------
// The proposal has to leave the identity.
//
// SU(N) with N >= 2 draws a traceless Hermitian generator, and U(1) draws a phase. The two are
// covered apart.
// ---------------------------------------------------------------------------------------------

/// A cold start sits at plaquette exactly 1. One sweep has to move it off that value.
///
/// A proposal that lands back on the identity gives `U' = U` and `ΔS = 0` for every link, so the
/// sweep reports full acceptance and leaves the configuration exactly where it started.
#[test]
fn test_metropolis_sweep_moves_a_cold_start_off_the_identity() {
    let lattice = Arc::new(LatticeComplex::new([2, 2, 2, 2], [true; 4]));
    let mut field =
        LatticeGaugeField::<SU3, 4, Complex<f64>, f64>::try_identity(lattice, 6.0).unwrap();
    let mut rng = Xoshiro256::new();

    let before = field.try_average_plaquette().unwrap();
    assert!(
        (before - 1.0).abs() < 1e-12,
        "a cold start should measure plaquette 1, measured {before}"
    );

    field.try_metropolis_sweep(0.3, &mut rng).unwrap();

    let after = field.try_average_plaquette().unwrap();
    assert!(
        after < 1.0 - 1e-9,
        "one sweep left the plaquette at {after}, so every proposal returned the identity"
    );
}

/// A hot start thermalizes: sweeps carry the average plaquette away from its initial value, and
/// the acceptance rate sits below 1 because some proposals raise the action.
#[test]
fn test_metropolis_sweep_thermalizes_a_hot_start() {
    let lattice = Arc::new(LatticeComplex::new([2, 2, 2, 2], [true; 4]));
    let mut rng = Xoshiro256::new();
    let mut field =
        LatticeGaugeField::<SU3, 4, Complex<f64>, f64>::try_random(lattice, 6.0, &mut rng).unwrap();

    let before = field.try_average_plaquette().unwrap();

    let mut rates = Vec::new();
    for _ in 0..5 {
        rates.push(field.try_metropolis_sweep(0.2, &mut rng).unwrap());
    }

    let after = field.try_average_plaquette().unwrap();
    assert!(
        (after - before).abs() > 1e-3,
        "five sweeps held the plaquette at {before}, so the field never moved"
    );
    assert!(
        rates.iter().any(|&r| r < 1.0),
        "every link was accepted in every sweep, which is what a no-op proposal does: {rates:?}"
    );
}

/// A U(1) Metropolis sweep must actually move the field.
///
/// `generate_small_su_n_update` builds a traceless Hermitian generator, which is the right Lie
/// algebra for SU(N) with N >= 2. U(1) is not SU(1): its generator is a phase, so the real Lie
/// algebra is one-dimensional while the *traceless* Hermitian 1x1 matrices are `{0}`. Imposing
/// tracelessness at `n = 1` makes every proposal the identity, so no update can be rejected and
/// the field never leaves its starting configuration.
///
/// This pins both halves: the acceptance rate must not be exactly 1, and the
/// configuration must actually change.
#[test]
fn test_u1_metropolis_sweep_moves_the_field() {
    let lattice = Arc::new(LatticeComplex::new([4, 4], [true, true]));
    let mut rng = Xoshiro256::from_seed(42);
    let mut field: LatticeGaugeField<U1, 2, Complex<f64>, f64> =
        LatticeGaugeField::identity(lattice, 2.0);

    let before = field
        .try_average_plaquette()
        .expect("an identity field has a well-defined plaquette");

    let mut ever_rejected = false;
    for _ in 0..20 {
        let acceptance = field
            .try_metropolis_sweep(0.6, &mut rng)
            .expect("a sweep over a populated lattice succeeds");
        if acceptance < 1.0 {
            ever_rejected = true;
        }
    }

    let after = field
        .try_average_plaquette()
        .expect("the swept field has a well-defined plaquette");

    assert!(
        ever_rejected,
        "every U(1) proposal was accepted: the generator is identically zero, so the \
         proposal equals the current link and no update can be rejected"
    );
    assert!(
        (after - before).abs() > 1e-9,
        "the U(1) field did not move: <P> stayed at {before} after 20 sweeps"
    );
}

/// The thermalized U(1) plaquette is `<P> = I_1(beta)/I_0(beta)`, which is above 0.9 for
/// `beta = 10`. A frozen field started hot would sit near zero instead.
#[test]
fn test_u1_metropolis_thermalizes_toward_the_exact_solution() {
    // Two dimensional U(1) has a closed-form average plaquette, <P> = I_1(beta) / I_0(beta),
    // and it is checked here at two widely separated couplings rather than one. A single point
    // is a weak oracle: a 2% band around beta = 10 also contains beta = 8 and beta = 12, so
    // matching there says little. Between beta = 2 and beta = 10 the exact value moves by 0.25,
    // and an implementation with the wrong action or the wrong coupling does not track that.
    //
    // Reference values from I_1/I_0 (scipy.special):
    //   beta =  2 -> 0.697775
    //   beta = 10 -> 0.948600
    //
    // The estimate is the mean over the measurement sweeps, not the plaquette of the final
    // configuration. One configuration is a single sample of a distribution whose spread here is
    // about 0.02, far too wide to test a 0.5% agreement against.
    for (beta, epsilon, exact) in [(2.0_f64, 1.0_f64, 0.697_775_f64), (10.0, 0.5, 0.948_600)] {
        let lattice = Arc::new(LatticeComplex::new([4, 4], [true, true]));
        let mut rng = Xoshiro256::from_seed(7);
        let mut field: LatticeGaugeField<U1, 2, Complex<f64>, f64> =
            LatticeGaugeField::random(lattice, beta, &mut rng);

        for _ in 0..200 {
            field
                .try_metropolis_sweep(epsilon, &mut rng)
                .expect("a sweep over a populated lattice succeeds");
        }

        let measurements = 300;
        let mut acc = 0.0;
        for _ in 0..measurements {
            field
                .try_metropolis_sweep(epsilon, &mut rng)
                .expect("a sweep over a populated lattice succeeds");
            acc += field
                .try_average_plaquette()
                .expect("the thermalized field has a well-defined plaquette");
        }
        let mean = acc / f64::from(measurements);

        // Measured: 1.58% at beta = 2 and 0.47% at beta = 10, the residual being finite-volume
        // and the O(epsilon^2) projection of the proposal. Three percent leaves room for a
        // platform whose rounding sends the chain down a different trajectory, while still
        // separating these two couplings, whose exact values differ by 36%.
        let deviation = (mean - exact).abs() / exact;
        assert!(
            deviation < 0.03,
            "beta = {beta}: <P> = {mean}, exact I_1/I_0 = {exact}, off by {:.2}%",
            deviation * 100.0
        );
    }
}

#[test]
fn test_metropolis_sweep_is_reproducible_from_its_seed() {
    // Every update draws from the rng, so the sweep order decides how the stream is consumed.
    // Two fields built from the same seed must therefore agree exactly, down to the bit.
    //
    // A sweep order taken from a `HashMap` would not satisfy this: `RandomState` advances a
    // thread-local counter per map, so the two fields below would receive different hashers
    // inside this one process and walk their links in different orders.
    let run = || {
        let lattice = Arc::new(LatticeComplex::new([4, 4], [true, true]));
        let mut rng = Xoshiro256::from_seed(7);
        let mut field: LatticeGaugeField<U1, 2, Complex<f64>, f64> =
            LatticeGaugeField::random(lattice, 10.0, &mut rng);
        let mut rates = Vec::new();
        for _ in 0..40 {
            rates.push(
                field
                    .try_metropolis_sweep(0.5, &mut rng)
                    .expect("a sweep over a populated lattice succeeds"),
            );
        }
        (
            rates,
            field
                .try_average_plaquette()
                .expect("the field has a well-defined plaquette"),
        )
    };

    let (rates_a, plaquette_a) = run();
    let (rates_b, plaquette_b) = run();

    assert_eq!(
        rates_a, rates_b,
        "the per-sweep acceptance rates must not depend on the hasher"
    );
    assert_eq!(
        plaquette_a, plaquette_b,
        "the same seed must give the same field, bit for bit"
    );
}

// ---------------------------------------------------------------------------------------------
// The proposal and the acceptance step, one update at a time.
// ---------------------------------------------------------------------------------------------

/// The generator `X = (U' U† - 1) / (iε)` of an update that is always accepted, at `beta = 0`.
fn generators<G: GaugeGroup>(epsilon: f64, draws: usize) -> Vec<Vec<Complex<f64>>> {
    let lattice = Arc::new(LatticeComplex::new([3, 3], [true, true]));
    let mut rng = Xoshiro256::from_seed(51);
    let mut field =
        LatticeGaugeField::<G, 2, Complex<f64>, f64>::try_random(lattice, 0.0, &mut rng).unwrap();
    let edge = LatticeCell::edge([1, 2], 1);
    let n = G::matrix_dim();
    (0..draws)
        .map(|_| {
            let before = field.link(&edge).unwrap().clone();
            assert!(
                field
                    .try_metropolis_update(&edge, epsilon, &mut rng)
                    .unwrap()
            );
            let step = field.link(&edge).unwrap().mul(&before.dagger());
            step.as_slice()
                .iter()
                .enumerate()
                .map(|(k, z)| {
                    let one = if k % (n + 1) == 0 { 1.0 } else { 0.0 };
                    (*z - one) / Complex::new(0.0, epsilon)
                })
                .collect()
        })
        .collect()
}

/// `E|X_ij|²` over the draws, and the largest `|E X_ij|`.
fn moments(samples: &[Vec<Complex<f64>>]) -> (Vec<f64>, f64) {
    let count = samples.len() as f64;
    let entries = samples[0].len();
    let square = (0..entries)
        .map(|k| samples.iter().map(|x| x[k].norm().powi(2)).sum::<f64>() / count)
        .collect();
    let mean = (0..entries)
        .map(|k| {
            let sum = samples
                .iter()
                .fold(Complex::new(0.0, 0.0), |acc, x| acc + x[k]);
            sum.norm() / count
        })
        .fold(0.0, f64::max);
    (square, mean)
}

/// The proposal is `exp(iεX)` to first order, with `X` Hermitian, traceless for SU(N), centred,
/// and built from draws `r + is` uniform on `[-1/2, 1/2)²`: off the diagonal `E|X_ij|² = 1/6`, on
/// it `X_ii = 2r` with `E X_ii² = 1/3`, and the last entry balances the trace with
/// `E X_NN² = (N-1)/3`.
#[test]
fn test_proposal_generator_has_the_moments_of_its_draws() {
    let epsilon = 1e-6;

    let samples = generators::<SU3>(epsilon, 6000);
    for x in &samples {
        for i in 0..3 {
            for j in 0..3 {
                let mirrored = Complex::new(x[j * 3 + i].re, -x[j * 3 + i].im);
                assert!((x[i * 3 + j] - mirrored).norm() < 1e-5, "X is Hermitian");
            }
        }
        assert!((x[0] + x[4] + x[8]).norm() < 1e-5, "X is traceless");
    }
    let (square, mean) = moments(&samples);
    let (off, on, last) = (1.0 / 6.0, 1.0 / 3.0, 2.0 / 3.0);
    let want = [off + on - off, off, off, off, on, off, off, off, last];
    for (k, (got, want)) in square.iter().zip(want).enumerate() {
        assert!(
            (got - want).abs() < 0.06 * want,
            "E|X|² entry {k}: {got}, {want}"
        );
    }
    assert!(mean < 0.04, "mean {mean}");

    // U(1) has no trace condition.
    let (square, mean) = moments(&generators::<U1>(epsilon, 6000));
    assert!((square[0] - on).abs() < 0.06 * on, "U(1): {}", square[0]);
    assert!(mean < 0.04, "mean {mean}");
}

/// The proposal width scales the step: `ε` enters linearly.
#[test]
fn test_proposal_scales_with_epsilon() {
    let narrow = generators::<SU2>(1e-7, 20);
    let wide = generators::<SU2>(1e-5, 20);
    for (a, b) in narrow.iter().zip(&wide) {
        for (x, y) in a.iter().zip(b) {
            assert!((*x - *y).norm() < 1e-4, "{x} against {y}");
        }
    }
}

/// A proposal that raises the action by hundreds is rejected and leaves the link alone; one that
/// lowers it is accepted.
#[test]
fn test_metropolis_accepts_downhill_and_rejects_steep_uphill() {
    let lattice = Arc::new(LatticeComplex::new([3, 3], [true, true]));
    let edge = LatticeCell::edge([1, 2], 1);
    let mut rng = Xoshiro256::from_seed(52);

    let mut cold = LatticeGaugeField::<SU2, 2, Complex<f64>, f64>::identity(lattice.clone(), 1e8);
    for _ in 0..50 {
        assert!(!cold.try_metropolis_update(&edge, 0.5, &mut rng).unwrap());
        assert_eq!(cold.link(&edge), Some(&LinkVariable::identity()));
    }
    assert_eq!(cold.try_metropolis_sweep(0.5, &mut rng).unwrap(), 0.0);

    // From the maximum of the action every proposal is downhill.
    let mut link = LinkVariable::<SU2, Complex<f64>, f64>::identity();
    link = link.scale(&Complex::new(-1.0, 0.0));
    for _ in 0..50 {
        let mut hot =
            LatticeGaugeField::<SU2, 2, Complex<f64>, f64>::identity(lattice.clone(), 1e8);
        hot.set_link(edge.clone(), link.clone());
        let before = hot.try_wilson_action().unwrap();
        assert!(hot.try_metropolis_update(&edge, 0.5, &mut rng).unwrap());
        assert_ne!(hot.link(&edge), Some(&link));
        assert!(hot.try_wilson_action().unwrap() < before);
    }

    // At infinite coupling downhill is an action change of minus infinity.
    let mut frozen =
        LatticeGaugeField::<SU2, 2, Complex<f64>, f64>::identity(lattice.clone(), f64::INFINITY);
    frozen.set_link(edge.clone(), link);
    assert!(frozen.try_metropolis_update(&edge, 0.5, &mut rng).unwrap());
}

/// Two-dimensional SU(2) has `<P> = I_2(β)/I_1(β)` in infinite volume (D. Gross and E. Witten,
/// Phys. Rev. D 21 (1980) 446, give the U(N) case; the SU(2) integral is a Bessel ratio). The
/// periodic 4x4 lattice corrects this by `(I_2/I_1)^16`, below 2e-3 here.
///
/// Reference value from Abramowitz and Stegun, table 9.8 and 9.9: `I_1(4) = 9.759465`,
/// `I_2(4) = 6.422189`.
#[test]
fn test_su2_metropolis_thermalizes_toward_the_exact_solution() {
    let exact = 6.422_189 / 9.759_465;
    let lattice = Arc::new(LatticeComplex::new([4, 4], [true, true]));
    let mut rng = Xoshiro256::from_seed(53);
    let mut field: LatticeGaugeField<SU2, 2, Complex<f64>, f64> =
        LatticeGaugeField::random(lattice, 4.0, &mut rng);
    for _ in 0..200 {
        field.try_metropolis_sweep(0.8, &mut rng).unwrap();
    }
    let measurements = 1500;
    let mut sum = 0.0;
    for _ in 0..measurements {
        field.try_metropolis_sweep(0.8, &mut rng).unwrap();
        sum += field.try_average_plaquette().unwrap();
    }
    let mean = sum / f64::from(measurements);
    assert!((mean - exact).abs() < 0.015, "<P> = {mean}, exact {exact}");
}

/// The rate of a sweep is the fraction of links whose update is accepted: the same updates made
/// one at a time from the same seed give the count.
#[test]
fn test_sweep_rate_is_the_accepted_fraction() {
    let lattice = Arc::new(LatticeComplex::new([3, 4], [true, true]));
    let field = LatticeGaugeField::<SU2, 2, Complex<f64>, f64>::try_random(
        lattice,
        6.0,
        &mut Xoshiro256::from_seed(54),
    )
    .unwrap();

    let mut stepwise = field.clone();
    let mut rng = Xoshiro256::from_seed(55);
    let mut accepted = 0;
    for edge in stepwise.link_cells() {
        if stepwise
            .try_metropolis_update(&edge, 1.5, &mut rng)
            .unwrap()
        {
            accepted += 1;
        }
    }
    assert!(
        (2..23).contains(&accepted),
        "both outcomes occur: {accepted}"
    );

    let mut swept = field;
    let rate = swept
        .try_metropolis_sweep(1.5, &mut Xoshiro256::from_seed(55))
        .unwrap();
    assert_eq!(rate, f64::from(accepted) / 24.0);
    assert!(swept.iter_links().eq(stepwise.iter_links()));
}
