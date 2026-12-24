//! Test the public binary, including both success and diagnostic channels.
use serde_json::Value;
use std::process::{Command, Output};

fn invoke(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_bdprocess"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn rejects_invalid_input_without_data() {
    for args in [
        &["list", "--limit", "0"][..],
        &["list", "--filter", "re:["],
        &["list", "--sort", "time"],
        &["list", "--limit", "4097"],
        &["list", "--limit", "2", "--limit", "3"],
    ] {
        let result = invoke(args);
        assert_eq!(result.status.code(), Some(2));
        assert!(result.stdout.is_empty());
        assert!(!result.stderr.is_empty());
    }
}

#[test]
fn schema_does_not_sample() {
    let result = invoke(&["--describe"]);
    assert!(result.status.success());
    let schema: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(schema["operations"][0]["effect"], "read");
    assert!(schema.get("rows").is_none());
}

#[test]
fn real_procfs_reports_coverage_without_arguments() {
    let result = invoke(&[
        "list", "--limit", "3", "--sort", "memory", "--format", "json",
    ]);
    assert!(result.status.success());
    let data: Value = serde_json::from_slice(&result.stdout).unwrap();
    let rows = data["rows"].as_array().unwrap();
    assert_eq!(
        rows.len(),
        data["matched"].as_u64().unwrap().min(3) as usize
    );
    assert!(!rows.is_empty());
    for pair in rows.windows(2) {
        assert!(pair[0]["rss_kib"].as_u64() >= pair[1]["rss_kib"].as_u64());
    }
    for row in rows {
        assert_eq!(row.as_object().unwrap().len(), 4);
        assert!(row.get("args").is_none());
    }
}

#[cfg(feature = "tui")]
#[test]
fn interactive_contract_checks_before_collecting() {
    let schema: Value = serde_json::from_slice(&invoke(&["--describe"]).stdout).unwrap();
    assert_eq!(schema["operations"][1]["interactive"], true);
    assert_eq!(schema["operations"][1]["formats"], serde_json::json!([]));
    for args in [
        &["tui", "--interval", "249"][..],
        &["tui", "--interval", "60001"],
        &["tui", "--filter", "re:["],
        &["tui", "--theme", "red"],
        &["--format", "json", "tui"],
        &["tui", "--format", "plain"],
        &["tui", "--paused", "--paused"],
        &["list", "--paused"],
    ] {
        let result = invoke(args);
        assert_eq!(result.status.code(), Some(2));
        assert!(result.stdout.is_empty() && !result.stderr.contains(&27));
    }
    let result = invoke(&["tui"]);
    assert_eq!(result.status.code(), Some(1));
    assert!(
        result.stdout.is_empty()
            && String::from_utf8_lossy(&result.stderr).contains("terminal required")
    );
}

#[cfg(not(feature = "tui"))]
#[test]
fn minimal_build_has_no_interactive_verb() {
    assert_eq!(invoke(&["tui"]).status.code(), Some(2));
    let schema: Value = serde_json::from_slice(&invoke(&["--describe"]).stdout).unwrap();
    assert_eq!(schema["operations"].as_array().unwrap().len(), 1);
}

#[test]
fn discovery_and_row_formats_share_a_schema() {
    for flag in ["--schema", "--capabilities", "--examples", "--man"] {
        let out = invoke(&[flag]);
        assert!(out.status.success() && !out.stdout.is_empty() && out.stderr.is_empty());
    }
    for shell in ["bash", "fish", "zsh"] {
        let out = invoke(&["--completions", shell]);
        assert!(out.status.success() && String::from_utf8_lossy(&out.stdout).contains("bdprocess"));
    }
    for fmt in ["jsonl", "csv", "tsv", "raw", "table"] {
        let out = invoke(&["list", "--format", fmt, "--limit", "1"]);
        assert!(out.status.success());
        let text = String::from_utf8(out.stdout).unwrap();
        match fmt {
            "jsonl" => assert!(serde_json::from_str::<Value>(&text).unwrap()["pid"].is_number()),
            "raw" => assert!(text.trim().parse::<u32>().is_ok()),
            _ => assert_eq!(text.lines().count(), 2),
        }
    }
}
