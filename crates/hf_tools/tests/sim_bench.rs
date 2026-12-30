//! Integration test for the headless `sim_bench` output contract (task 22.3).

use std::process::Command;

#[test]
fn sim_bench_short_run_prints_summary_line() {
    let bin = env!("CARGO_BIN_EXE_sim_bench");
    let output = Command::new(bin)
        .args([
            "--players",
            "4",
            "--units",
            "16",
            "--ticks",
            "50",
            "--seed",
            "1",
        ])
        .output()
        .expect("spawn sim_bench");

    assert!(
        output.status.success(),
        "sim_bench exited with {:?}: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    let line = stdout
        .lines()
        .find(|line| line.starts_with("sim_bench: "))
        .unwrap_or_else(|| panic!("missing summary line in stdout:\n{stdout}"));
    let parts: Vec<&str> = line.split_whitespace().collect();
    assert_eq!(parts.len(), 13, "unexpected summary line: {line:?}");
    assert_eq!(
        &parts[..7],
        &["sim_bench:", "players", "4", "units", "16", "ticks", "50"],
        "unexpected summary prefix: {line:?}"
    );
    assert_eq!(parts[7], "avg_ms");
    assert_eq!(parts[9], "p95_ms");
    assert_eq!(parts[11], "checksum");
    let avg: f64 = parts[8]
        .parse()
        .unwrap_or_else(|_| panic!("bad avg_ms in {line:?}"));
    let p95: f64 = parts[10]
        .parse()
        .unwrap_or_else(|_| panic!("bad p95_ms in {line:?}"));
    assert!(avg >= 0.0, "negative avg_ms in {line:?}");
    assert!(p95 >= 0.0, "negative p95_ms in {line:?}");
    assert!(
        u64::from_str_radix(parts[12], 16).is_ok(),
        "bad checksum in {line:?}"
    );
    assert!(
        parts[8].contains('.') && parts[10].contains('.'),
        "timings must have one decimal: {line:?}"
    );
}

#[test]
fn sim_bench_rejects_invalid_arguments() {
    let bin = env!("CARGO_BIN_EXE_sim_bench");
    let output = Command::new(bin)
        .args(["--players", "9"])
        .output()
        .expect("spawn sim_bench");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("--players"), "stderr was: {stderr}");
}
