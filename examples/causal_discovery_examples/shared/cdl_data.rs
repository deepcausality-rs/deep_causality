/*
 * SPDX-License-Identifier: MIT
 * Copyright (c) 2023 - 2026. The DeepCausality Authors and Contributors. All Rights Reserved.
 */

//! Shared test-data writers for the CDL examples, kept out of the example `main`s
//! so each example reads as the pipeline it demonstrates.

use std::fs::File;
use std::io::Write;

/// Writes 600 readings of a simulated pump station
/// (`valve_opening,pump_speed,ambient_temp,flow`) and returns the path of the CSV.
///
/// The flow is the product of the valve opening and the pump speed, with 2 % sensor noise; the
/// ambient temperature has no influence on it.
pub fn write_surd_test_csv() -> String {
    let mut state = 0x2545_F491_4F6C_DD1D_u64;
    let mut uniform = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 11) as f64 / (1u64 << 53) as f64
    };
    let mut csv_data = String::from("valve_opening,pump_speed,ambient_temp,flow\n");
    for _ in 0..600 {
        let valve = uniform();
        let speed = 500.0 + 1000.0 * uniform();
        let temperature = 10.0 + 20.0 * uniform();
        let flow = 0.1 * valve * speed * (0.98 + 0.04 * uniform());
        csv_data.push_str(&format!(
            "{valve:.4},{speed:.1},{temperature:.2},{flow:.3}\n"
        ));
    }
    let file_path = "./test_data.csv";
    File::create(file_path)
        .unwrap()
        .write_all(csv_data.as_bytes())
        .unwrap();
    file_path.to_string()
}
