# SURD verification examples

These examples check the Rust SURD-states port against the reference implementation and
against the results published with it.

The algorithm comes from:

> Álvaro Martínez-Sánchez and Adrián Lozano-Durán. "Observational causality by states and
> interaction type for scientific discovery." arXiv:2505.10878, 2025.
> (`../../papers/surd-state.pdf`)

The reference implementation is `surd_states` in <https://github.com/ALD-Lab/SURD-states>.
Every reference value in this directory was taken at commit `7f66f5f`.

Each example is a standalone binary. It prints one `PASS`/`FAIL` line per check and exits
non-zero on any failure, so it runs in CI.

## Running

```bash
cargo run -p deep_causality_algorithms --example verification_surd_reference
cargo run --release -p deep_causality_algorithms --example verification_surd_benchmarks
```

Add `--features parallel` to run the per-target-state decomposition in parallel. The result
is the same.

## What gets checked, and against what

The two examples answer different questions.

1. **Does the port compute what the reference computes?** Both run on identical tables, and
   every output is compared to rounding error.
2. **Does the port reproduce the published results?** The port regenerates the paper's two
   validation systems and compares with the numbers the authors' notebooks print.

### `verification_surd_reference`: port against reference, same input

Reads `data/reference_cases.txt`: sixteen joint tables, each followed by everything the
reference returned for it. The example runs `surd_states` and `surd_states_cdl` on each table
and compares, to `1e-10` bits:

- the information leak,
- the mutual information of every source combination,
- every redundant, unique and synergistic increment,
- the state maps.

The tables cover one, two and three sources, target and source axes of different sizes, skewed
target marginals, zero cells, and states that never occur. Five of them are the reproduction
cases of [issue 878](https://github.com/deepcausality-rs/deep_causality/issues/878).

**State maps are compared as `causal + non_causal`.** The reference returns one signed map per
term; the port returns the positive and the negative part separately. The reference also fills
fewer maps than the port:

| | Reference | Port |
|---|---|---|
| Redundant maps | pairs of variables only, one per target state | every redundant increment |
| Unique maps | the last single variable of the order | the same |
| Synergistic maps | pairs only | every synergistic increment |
| One source variable | unique map left at zero | unique map filled |
| A single variable with a zero increment | maps left at zero | maps filled |

The example compares every row the reference filled, 101 rows across the sixteen tables, and
reports the rows the reference left empty as a separate count.

### `verification_surd_benchmarks`: port against the published results

Simulates the source-dependent and the target-dependent benchmark of the paper (Figs. 2 and 3).
For each of the three signals it bins `(q_i(n+1); q1(n), q2(n), q3(n))` into a 51⁴ histogram,
runs `surd_states`, and compares the eleven normalized causalities and the information leak
with the output stored in `examples/E01_benchmark_source.ipynb` and
`examples/E02_benchmark_target.ipynb` of the reference repository.

The systems, the bin count, the bin edges and the sample count are the notebooks'. The stored
outputs were produced with 5·10⁴ time steps, which the example uses.

**The random stream differs.** The notebooks draw from NumPy; the example draws from
`Xoshiro256`. With 4·10⁴ samples in 51⁴ cells the estimates carry sampling error, so the
comparison uses a tolerance of `0.02` on each normalized value. Nine seeds gave these largest
differences from the published values, per signal:

| Seed | Source 1 | Source 2 | Source 3 | Target 1 | Target 2 | Target 3 |
|---|---|---|---|---|---|---|
| 1 | 0.0049 | 0.0035 | 0.0072 | 0.0066 | 0.0018 | 0.0075 |
| 2 | 0.0017 | 0.0033 | 0.0056 | 0.0027 | 0.0046 | 0.0021 |
| 3 | 0.0022 | 0.0033 | 0.0018 | 0.0104 | 0.0045 | 0.0031 |
| 4 | 0.0052 | 0.0035 | 0.0035 | 0.0026 | 0.0023 | 0.0042 |
| 5 | 0.0021 | 0.0027 | 0.0021 | 0.0056 | 0.0062 | 0.0060 |
| 6 | 0.0060 | 0.0053 | 0.0054 | 0.0024 | 0.0045 | 0.0047 |
| 7 | 0.0032 | 0.0042 | 0.0045 | 0.0059 | 0.0022 | 0.0054 |
| 8 | 0.0029 | 0.0023 | 0.0042 | 0.0072 | 0.0032 | 0.0041 |
| 10 (default) | 0.0132 | 0.0033 | 0.0038 | 0.0075 | 0.0045 | 0.0045 |

Two arguments change the run: the number of time steps and the seed.

```bash
cargo run --release -p deep_causality_algorithms --example verification_surd_benchmarks -- 50000 3
```

The published values hold for 5·10⁴ steps only. Signal 1 of either system is white noise, yet
the notebooks report about half of its entropy as explained by the sources: a histogram this
sparse overstates mutual information. With 2·10⁶ steps the leak of signal 1 in the
target-dependent system rises from 47 % to 93 %.
For any step count other than 5·10⁴ the example prints the comparison without judging it.

## Reference data

`data/reference_cases.txt` is a sequence of blocks, one per table:

```text
case <name>
shape <d0> <d1> ...                  dimensions, target first
p <v> ...                            the table, row-major
leak <v>                             information leak
mi|ir|is <i,j,..> <v>                mutual, redundant-or-unique, synergistic information
rd|un|sy <i,j,..> <AxBx..> <v> ...   a state map: key, shape, row-major values
end
```

Keys are 1-based source-variable indices. `ir` holds redundant increments under keys of two or
more variables and unique increments under single keys, as the reference does.

The same values are pinned as literals in
`tests/causal_discovery/surd/surd_reference_tests.rs`, so `cargo test` and `bazel test` check
them without reading a file.

### Regenerating it

`reference/capture_reference_cases.py` builds the sixteen tables and runs the reference on
each. It needs NumPy and a checkout of the reference repository.

```bash
git clone https://github.com/ALD-Lab/SURD-states.git
python reference/capture_reference_cases.py reference SURD-states/src data/reference_cases.txt
```

`surd.py` imports plotting libraries at module level. `surd_states` uses NumPy alone, so
`reference/ref_common.py` registers empty placeholder modules for the plotting imports instead
of installing them. The reference function itself runs unmodified.

## Where the port and the reference differ

These are deliberate. None changes a value in `data/reference_cases.txt`.

- **Causal and non-causal parts.** The port applies the sign per joint source state, before
  summing out the variables that are not in a map's key (Eqs. S17, S19, S22, S24, S27, S29).
  The reference notebooks take the positive part after that sum. The two agree wherever a map
  has no summed-out variable, and their signed totals always agree.
- **Ranking resolution.** The port ranks specific informations on a grid of `1e-9` bits and
  keeps the original order within a grid cell. The reference sorts the raw values. A result
  differs only when two specific informations lie within `1e-9` of each other.
- **Zero increments.** The port leaves out a term whose increment is below `1e-14` bits. The
  reference stores a zero.
- **Constant target.** When `H(target)` is zero the port reports an information leak of zero.
  The reference divides by zero.
- **`max_order`.** The port can stop at combinations of `k` variables. The reference always
  uses all of them.
