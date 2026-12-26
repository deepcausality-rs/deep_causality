#!/usr/bin/env bash
#
# SPDX-License-Identifier: MIT
# Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
#
# Usage: scripts/run_examples.sh <package> <example>...
#
# Runs each example of the package in release mode and reports its time. Every example runs, also
# after a failure; the script fails when one of them exits non-zero.

set -uo pipefail

if [ $# -lt 2 ]; then
    echo "usage: $0 <package> <example>..." >&2
    exit 2
fi

package="$1"
shift
failed=""
for example in "$@"; do
    echo "::group::${example}"
    start=$(date +%s)
    if cargo run --release -q -p "${package}" --example "${example}"; then
        echo "PASS ${example} ($(( $(date +%s) - start ))s)"
    else
        rc=$?
        echo "::error::example '${example}' exited ${rc}"
        failed="${failed} ${example}"
    fi
    echo "::endgroup::"
done

if [ -n "${failed}" ]; then
    echo "::error::Failing examples:${failed}"
    exit 1
fi
echo "All $# examples passed."
