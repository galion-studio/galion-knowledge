// SPDX-License-Identifier: MIT
// Copyright (c) 2026 Galion Labs

//! Read GPU utilisation from nvidia-smi. If the tool is missing or the line
//! cannot be parsed, the caller logs `not measured`. Nothing here is invented.

use std::process::Command;

use crate::format_stat;

#[derive(Debug, Clone)]
pub struct GpuSample {
    pub util_pct: Option<f64>,
    pub mem_util_pct: Option<f64>,
    pub mem_used_mib: Option<f64>,
    pub mem_total_mib: Option<f64>,
    pub power_w: Option<f64>,
}

pub fn sample_once() -> Option<Vec<GpuSample>> {
    let output = Command::new("nvidia-smi")
        .args([
            "--query-gpu=utilization.gpu,utilization.memory,memory.used,memory.total,power.draw",
            "--format=csv,noheader,nounits",
        ])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut rows = Vec::new();
    for line in text.lines() {
        let columns: Vec<&str> = line.split(',').map(str::trim).collect();
        if columns.len() < 5 {
            continue;
        }
        rows.push(GpuSample {
            util_pct: parse_metric(columns[0]),
            mem_util_pct: parse_metric(columns[1]),
            mem_used_mib: parse_metric(columns[2]),
            mem_total_mib: parse_metric(columns[3]),
            power_w: parse_metric(columns[4]),
        });
    }
    if rows.is_empty() {
        None
    } else {
        Some(rows)
    }
}

pub fn format_sample(index: usize, sample: &GpuSample) -> String {
    format!(
        "gpu index={index} util_pct={} mem_util_pct={} mem_used_mib={} mem_total_mib={} power_w={}",
        format_stat(sample.util_pct),
        format_stat(sample.mem_util_pct),
        format_stat(sample.mem_used_mib),
        format_stat(sample.mem_total_mib),
        format_stat(sample.power_w)
    )
}

fn parse_metric(text: &str) -> Option<f64> {
    let text = text.trim();
    if text.is_empty()
        || text.eq_ignore_ascii_case("n/a")
        || text.contains('[')
        || text.contains("Not Supported")
    {
        return None;
    }
    text.parse::<f64>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_csv_row_and_leaves_na_unmeasured() {
        assert_eq!(parse_metric("37"), Some(37.0));
        assert_eq!(parse_metric("45.20"), Some(45.20));
        assert_eq!(parse_metric("[N/A]"), None);
        assert_eq!(parse_metric("N/A"), None);
        let sample = GpuSample {
            util_pct: Some(37.0),
            mem_util_pct: None,
            mem_used_mib: Some(2400.0),
            mem_total_mib: Some(8188.0),
            power_w: None,
        };
        let line = format_sample(0, &sample);
        assert!(line.contains("util_pct=37.000"));
        assert!(line.contains("mem_util_pct=not measured"));
        assert!(line.contains("power_w=not measured"));
    }
}
