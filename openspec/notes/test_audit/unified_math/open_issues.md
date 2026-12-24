
### Open points for a decision

None of these is changed here.

- **uncertain**: independent quantities drawn from one session at the same indices share their entropy. The docs now say to use one seed each; a real fix needs an API change. `SampleSession::qmc` has no effect on `expected_value`. Chains of about 590 (debug) or 5,200 (release) operations overflow a 2 MiB stack. `eq_uncertain(∞, ∞)` is false while `equals(∞)` is true. `rusty-fork` is an unused dev-dependency.
- **tensor**: `CrossConfig::tol` is not used by the cross. `is_zero()` is false for `x * 0`. An order-0 `one()` has `1 + 1 = 0`. `norm()` of nearly cancelling sums resolves only to `√ε`. NaN tolerances pass validation. `safe_div` treats `|x| < ε` as zero. `mean_axes` is wrong from 2³² elements upwards. An empty batch in `batch_mat_mul` is an error.
- **linear**: `norm_inf` ignores NaN while `norm_l2` returns it. `zero()` is 0×0, so `a + zero()` panics.
- **stats**: `Normal::new` accepts a negative σ and a NaN mean. The normal quantile is capped near 8.13 σ. `Categorical` at `BFloat16` saturates at a total weight of 256. The logistic tolerance is an absolute step.
- **num**: conversions of `-0.0`, `-0.5` and `127.5` to integers are not consistent across types. `%` on `Float106` has an absolute error near `2⁻¹⁵⁹·|a|`.
- **num_complex, num_dual**: `0.powc(p)` and division by infinity are NaN. The slope of `sqrt` at a constant zero is NaN.
- **metric**: `tensor_product` loses the generator order, and `is_lorentzian` ignores null generators.
- **rand**: `random_ratio` has a modulo bias below 2⁻³². `fill_bytes` follows the native byte order.
- **core**: `apply` on `PropagatingEffect` does not agree with `bind`.


https://github.com/deepcausality-rs/deep_causality/pull/919 