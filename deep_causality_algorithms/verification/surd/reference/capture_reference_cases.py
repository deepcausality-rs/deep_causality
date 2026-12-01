#
# SPDX-License-Identifier: MIT
# Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
#
"""Runs the SURD-states reference on the joint tables of `data/reference_cases.txt`.

usage: capture_reference_cases.py <this_directory> <SURD-states/src> <out_file>
"""
import sys
import numpy as np

sys.path.insert(0, sys.argv[1])
from ref_common import load_reference, write_case  # noqa: E402

surd, _ = load_reference(sys.argv[2])
out = sys.argv[3]

cases = {}
cases["issue1_skewed_target"] = np.array([0.30, 0.00, 0.10, 0.60]).reshape(2, 2)
cases["issue2_uniform_target"] = np.array([0.40, 0.10, 0.05, 0.45]).reshape(2, 2)
cases["issue3_unequal_states"] = np.array([0.20, 0.10, 0.10, 0.05, 0.25, 0.30]).reshape(2, 3)
p4 = np.zeros(27)
for t in range(3):
    for s2 in range(3):
        p4[t * 9 + t * 3 + s2] = 1.0 / 9.0
cases["issue4_independent_source"] = p4.reshape(3, 3, 3)
base = [(1 + (i * 3) % 5) for i in range(8)]
p5 = np.zeros(27)
for t in range(2):
    for x in range(2):
        for y in range(2):
            p5[t * 9 + x * 3 + y] = base[t * 4 + x * 2 + y]
cases["issue5_empty_state"] = p5.reshape(3, 3, 3)


def idx(t, a, b, c):
    return ((t * 2 + a) * 2 + b) * 2 + c


lr = np.full(16, 0.001)
lr[idx(0, 0, 0, 0)] += 0.20
lr[idx(0, 0, 1, 1)] += 0.20
lr[idx(0, 0, 1, 0)] += 0.05
lr[idx(1, 1, 0, 0)] += 0.20
lr[idx(1, 1, 1, 1)] += 0.20
lr[idx(1, 1, 0, 1)] += 0.05
lr[idx(0, 1, 0, 0)] += 0.02
lr[idx(1, 0, 1, 1)] += 0.02
cases["level_raise_2222"] = lr.reshape(2, 2, 2, 2)

cases["doc_example_222"] = np.array([0.1, 0.2, 0.0, 0.2, 0.3, 0.0, 0.1, 0.1]).reshape(2, 2, 2)
cases["consistency_222"] = np.array(
    [0.40, 0.05, 0.02, 0.03, 0.03, 0.02, 0.05, 0.40]
).reshape(2, 2, 2)

rng = np.random.default_rng(20261201)
for shape in [(3, 2, 4), (4, 3, 2), (2, 3, 3, 2), (3, 3, 3, 3), (5, 4), (3, 4, 2, 3)]:
    # Integer counts keep the table exactly representable in the text file.
    cases["random_" + "".join(map(str, shape))] = rng.integers(1, 60, size=shape).astype(float)
sp = rng.integers(0, 12, size=(3, 4, 3)).astype(float)
sp[sp < 5] = 0.0
cases["random_sparse_343"] = sp
sk = rng.integers(1, 9, size=(3, 3, 4)).astype(float)
sk[0] *= 40.0
cases["random_skewed_334"] = sk

with open(out, "w") as f:
    for name, p in cases.items():
        write_case(f, name, p, surd)
print("wrote", len(cases), "cases to", out)
