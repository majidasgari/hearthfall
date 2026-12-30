//! End-to-end check for the headless `ai_match` tool (task 17.6).

use std::fs;
use std::process::Command;

#[test]
fn ai_match_runs_two_short_matches_and_writes_report() {
    let bin = env!("CARGO_BIN_EXE_ai_match");
    let report_path =
        std::env::temp_dir().join(format!("hf_ai_match_report_{}.txt", std::process::id()));
    let output = Command::new(bin)
        .args([
            "--a",
            "standard",
            "--b",
            "easy",
            "--matches",
            "2",
            "--seed",
            "1",
            "--map",
            "open_plains",
            "--size",
            "120",
            "--max-ticks",
            "150",
            "--report",
        ])
        .arg(&report_path)
        .output()
        .expect("spawn ai_match");

    assert!(
        output.status.success(),
        "ai_match exited with {:?}: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8_lossy(&output.stdout);
    let lines: Vec<&str> = stdout.lines().collect();
    let match_lines = lines.iter().filter(|l| l.starts_with("match ")).count();
    assert_eq!(match_lines, 2, "stdout was:\n{stdout}");
    let last = lines.last().copied().unwrap_or("");
    assert!(
        last.starts_with("ai_match: a "),
        "unexpected final line: {last:?}"
    );

    let report = fs::read_to_string(&report_path).expect("read ai_match report");
    let _ = fs::remove_file(&report_path);
    assert!(report.contains("era_reached"), "report was:\n{report}");
    assert!(report.contains("attack_tick"), "report was:\n{report}");
    assert!(
        report.starts_with("match 1 seed 1"),
        "report was:\n{report}"
    );
    assert!(
        report.contains("ai_match: a "),
        "report missing summary:\n{report}"
    );
}

#[test]
fn standard_reaches_era_three_and_attacks_within_default_budget() {
    let bin = env!("CARGO_BIN_EXE_ai_match");
    let report_path =
        std::env::temp_dir().join(format!("hf_ai_match_standard_{}.txt", std::process::id()));
    let output = Command::new(bin)
        .args([
            "--a",
            "standard",
            "--b",
            "easy",
            "--matches",
            "1",
            "--seed",
            "1",
            "--report",
        ])
        .arg(&report_path)
        .output()
        .expect("spawn ai_match");
    assert!(
        output.status.success(),
        "ai_match exited with {:?}: {}",
        output.status.code(),
        String::from_utf8_lossy(&output.stderr)
    );
    let report = fs::read_to_string(&report_path).expect("read ai_match report");
    let _ = fs::remove_file(&report_path);
    let line = report
        .lines()
        .find(|line| line.starts_with("a era_reached "))
        .unwrap_or_else(|| panic!("missing Standard era line in report:\n{report}"));
    let parts: Vec<&str> = line.split_whitespace().collect();
    assert_eq!(parts.len(), 5, "unexpected report line: {line:?}");
    assert_eq!(parts[0], "a");
    assert_eq!(parts[1], "era_reached");
    assert_eq!(parts[2], "3", "Standard did not reach Era III: {line:?}");
    assert_eq!(parts[3], "attack_tick");
    let attack_tick: u32 = parts[4]
        .parse()
        .unwrap_or_else(|_| panic!("bad attack tick in {line:?}"));
    assert!(
        attack_tick > 0,
        "Standard did not issue AttackMove: {line:?}"
    );
}

#[test]
fn ai_match_rejects_unknown_map() {
    let bin = env!("CARGO_BIN_EXE_ai_match");
    let output = Command::new(bin)
        .args(["--a", "standard", "--b", "easy", "--map", "no_such_map"])
        .output()
        .expect("spawn ai_match");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("unknown map"), "stderr was: {stderr}");
}
